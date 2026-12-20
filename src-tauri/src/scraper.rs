//! Mobalytics letöltés: a sima HTTP kérést a Cloudflare 403-mal dobja, ezért egy rejtett
//! WebView2 ablak tölti be a nyilvános oldalt, és az oldalba ágyazott JSON-t küldi vissza.
//! Csak importkor fut – játék közben semmi hálózat.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::oneshot;

pub const BASE: &str = "https://mobalytics.gg";

#[derive(Default)]
pub struct Pending {
    seq: AtomicU64,
    map: Mutex<HashMap<String, oneshot::Sender<Result<String, String>>>>,
}

impl Pending {
    pub fn resolve(&self, id: &str, res: Result<String, String>) {
        if let Some(tx) = self.map.lock().unwrap().remove(id) { let _ = tx.send(res); }
    }
}

const EXTRACT_BUILD: &str = r#"() => {
  const st = window.__PRELOADED_STATE__; if (!st) return null;
  const seen = new Set(); const stack = [st];
  while (stack.length) {
    const o = stack.pop();
    if (!o || typeof o !== 'object' || seen.has(o)) continue; seen.add(o);
    if (o.data && o.data.buildVariants && Array.isArray(o.content))
      return JSON.stringify({ slugifiedName: o.slugifiedName, data: o.data, tags: o.tags, author: o.author, updatedAt: o.updatedAt,
        content: o.content });
    for (const k of Object.keys(o)) stack.push(o[k]);
  }
  return null;
}"#;

const EXTRACT_LIST: &str = r#"() => {
  if (!window.__PRELOADED_STATE__ || document.readyState === 'loading') return null;
  const out = new Map();
  document.querySelectorAll('a[href^="/poe-2/builds/"]').forEach(a => {
    const href = a.getAttribute('href').split('#')[0].split('?')[0];
    if (href.split('/').length !== 4) return;
    const name = (a.innerText || a.textContent || '').trim().split('\n')[0].trim();
    const img = a.querySelector('img'); const prev = out.get(href) || {};
    out.set(href, { url: location.origin + href,
      name: (name.length > (prev.name || '').length && name.length < 140) ? name : (prev.name || ''),
      image: prev.image || (img && img.src) || null });
  });
  return out.size ? JSON.stringify([...out.values()]) : null;
}"#;

fn script(id: &str, extract: &str) -> String {
    format!(
        r#"(function() {{
  if (window.top !== window) return;
  const ID = {id:?}; const extract = {extract};
  let done = false;
  const send = (ok, payload) => {{
    if (done) return; done = true;
    try {{ window.__TAURI_INTERNALS__.invoke('scrape_result', {{ id: ID, ok, payload }}); }} catch (e) {{}}
  }};
  const t = setInterval(() => {{ try {{ const r = extract(); if (r) {{ clearInterval(t); send(true, r); }} }} catch (e) {{}} }}, 120);
  setTimeout(() => {{ clearInterval(t); send(false, 'timeout'); }}, 28000);
}})();"#
    )
}

pub fn normalize_url(input: &str) -> Result<String, String> {
    let s = input.trim();
    if s.is_empty() { return Err("Üres link".into()); }
    let full = if s.starts_with("http") { s.to_string() }
        else if s.starts_with('/') { format!("{BASE}{s}") }
        else { format!("{BASE}/poe-2/builds/{s}") };
    let no_q = full.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').to_string();
    if !no_q.starts_with("https://mobalytics.gg/poe-2/") { return Err("Csak mobalytics.gg/poe-2 linket tudok importálni".into()); }
    Ok(no_q)
}

async fn load(app: &AppHandle, url: &str, extract: &str) -> Result<String, String> {
    let pending = app.state::<Pending>();
    let id = pending.seq.fetch_add(1, Ordering::Relaxed).to_string();
    let (tx, rx) = oneshot::channel();
    pending.map.lock().unwrap().insert(id.clone(), tx);

    let label = format!("scraper-{id}");
    let win = WebviewWindowBuilder::new(app, &label, WebviewUrl::External(url.parse().map_err(|e| format!("{e}"))?))
        .title("PoE2 Build Helper – letöltés")
        .visible(false)
        .skip_taskbar(true)
        .initialization_script(script(&id, extract).as_str())
        .build()
        .map_err(|e| format!("Nem sikerült a letöltő ablakot létrehozni: {e}"))?;

    let res = tokio::time::timeout(Duration::from_secs(30), rx).await;
    let _ = win.destroy();
    pending.map.lock().unwrap().remove(&id);
    match res {
        Ok(Ok(r)) => r.map_err(|_| "Időtúllépés – a Mobalytics nem adott build adatot (Cloudflare vagy megváltozott oldal?)".into()),
        _ => Err("Időtúllépés a Mobalytics letöltésnél".into()),
    }
}

pub async fn fetch_build_json(app: &AppHandle, url: &str) -> Result<String, String> {
    load(app, url, EXTRACT_BUILD).await
}

pub async fn fetch_list_json(app: &AppHandle, path: &str) -> Result<String, String> {
    if !path.starts_with("/poe-2/") { return Err("Érvénytelen lista útvonal".into()); }
    load(app, &format!("{BASE}{path}"), EXTRACT_LIST).await
}
