// Buildkezelő ablak
const { invoke, listen, esc, icon, ico, evaluationHtml, errText } = window.H;
const $ = (s) => document.querySelector(s);

let S = null;
let remote = [];          // böngészési lista
let classFilter = 'all';
const busy = new Set();   // éppen importált URL-ek
const CLASSES = ['warrior', 'monk', 'sorceress', 'witch', 'ranger', 'mercenary', 'huntress', 'druid', 'duelist', 'shadow', 'templar', 'marauder'];
const LIST_CACHE_KEY = 'p2bh.list.v1';

document.querySelectorAll('[data-i]').forEach((el) => { el.outerHTML = icon(el.dataset.i); });
document.querySelectorAll('[data-win]').forEach((b) => {
  b.innerHTML = icon({ minimize: 'min', maximize: 'max', close: 'close' }[b.dataset.win]);
  b.addEventListener('click', () => invoke('win_action', { action: b.dataset.win }));
});

// ---- navigáció ----
function go(page) {
  document.querySelectorAll('aside nav button').forEach((b) => b.classList.toggle('on', b.dataset.page === page));
  document.querySelectorAll('main section').forEach((s) => s.classList.toggle('on', s.id === `page-${page}`));
  $('main').scrollTop = 0;
  if (page === 'browse' && !remote.length) loadList(false);
}
document.querySelectorAll('aside nav button').forEach((b) => b.addEventListener('click', () => go(b.dataset.page)));

// ---- toast ----
function toast(text, kind = 'ok') {
  const t = document.createElement('div');
  t.className = `toast ${kind}`;
  t.innerHTML = `${icon(kind === 'ok' ? 'check' : 'close')}<span>${esc(text)}</span>`;
  $('#toasts').appendChild(t);
  setTimeout(() => { t.style.transition = 'opacity .3s'; t.style.opacity = '0'; setTimeout(() => t.remove(), 300); }, 4200);
}

// ---- import ----
async function doImport(url) {
  if (!url || busy.has(url)) return;
  busy.add(url); renderRemote(); renderImportBtn();
  try {
    const r = await invoke('import_build', { url });
    toast(`${r.name} – ${r.variants} variáns importálva (${(r.millis / 1000).toFixed(1)} mp)`);
    return true;
  } catch (e) {
    toast(errText(e), 'err');
    return false;
  } finally { busy.delete(url); renderRemote(); renderImportBtn(); }
}
function renderImportBtn() {
  const b = $('#import'); const on = [...busy].length > 0 && busy.has($('#url').value.trim());
  b.disabled = on; b.innerHTML = on ? '<span class="spinner"></span>Letöltés…' : 'Importálás';
}
$('#import').addEventListener('click', async () => { if (await doImport($('#url').value.trim())) $('#url').value = ''; });
$('#url').addEventListener('keydown', (e) => { if (e.key === 'Enter') $('#import').click(); });

// ---- Buildjeim ----
const ago = (ts) => {
  const d = Math.max(0, Date.now() / 1000 - ts);
  if (d < 3600) return `${Math.max(1, Math.round(d / 60))} perce`;
  if (d < 86400) return `${Math.round(d / 3600)} órája`;
  return `${Math.round(d / 86400)} napja`;
};

function renderBuilds() {
  $('#nbuilds').textContent = S.builds.length || '';
  if (!S.builds.length) {
    $('#grid').innerHTML = `<div class="empty bigempty"><div class="big">${icon('library')}</div><h4>Még nincs mentett build</h4>
      <div>Illeszd be fent egy Mobalytics build linkjét, vagy válassz a böngészőben.</div><br>
      <button class="btn primary" data-go="browse">${icon('search')} Buildek böngészése</button></div>`;
    return;
  }
  $('#grid').innerHTML = S.builds.map((b) => {
    const active = b.slug === S.activeSlug;
    const opts = b.variants.map((v) => `<option value="${v.index}" ${active && v.index === S.variantIndex ? 'selected' : ''}>${esc(v.label)}</option>`).join('');
    return `<div class="bcard ${active ? 'active' : ''}" data-slug="${esc(b.slug)}">
      <div class="cv" style="${b.cover && H.imgOk(b.cover) ? `background-image:url('${esc(b.cover)}')` : ''}"></div>
      ${active ? '<span class="badge">AKTÍV</span>' : ''}
      <div class="bd">
        <div class="ttl">${ico(b.classIcon, 48, 'round')}<h3>${esc(b.name)}</h3></div>
        <div class="meta">
          ${b.ascendancy || b.class ? `<span class="chip gold">${esc(b.ascendancy || b.class)}</span>` : ''}
          ${b.author ? `<span class="chip">by ${esc(b.author)}</span>` : ''}
          <span class="chip">${b.variants.length} variáns</span>
          <span class="chip">frissítve ${ago(b.fetchedAt)}</span>
        </div>
        <div class="ft">
          <select data-act="variant" title="Variáns">${opts}</select>
          <button class="btn sm ${active ? '' : 'primary'}" data-act="use">${active ? 'Aktív' : 'Aktiválás'}</button>
          <button class="icon-btn" data-act="open" title="Megnyitás a Mobalyticsen">${icon('external')}</button>
          <button class="icon-btn" data-act="refresh" title="Újra letöltés">${busy.has(b.url) ? '<span class="spinner"></span>' : icon('refresh')}</button>
          <button class="icon-btn" data-act="del" title="Törlés">${icon('trash')}</button>
        </div>
      </div></div>`;
  }).join('');
}

$('#grid').addEventListener('click', (e) => {
  const g = e.target.closest('[data-go]'); if (g) return go(g.dataset.go);
  const card = e.target.closest('.bcard'); const act = e.target.closest('[data-act]');
  if (!card || !act) return;
  const b = S.builds.find((x) => x.slug === card.dataset.slug);
  const a = act.dataset.act;
  if (a === 'use') invoke('set_active', { slug: b.slug, variant: +card.querySelector('select').value });
  if (a === 'open') invoke('open_build_page', { url: b.url });
  if (a === 'refresh') doImport(b.url).then(renderBuilds);
  if (a === 'del') {
    if (act.dataset.confirm) invoke('delete_build', { slug: b.slug });
    else { act.dataset.confirm = '1'; act.style.color = 'var(--bad)'; act.title = 'Kattints újra a törléshez'; setTimeout(() => { delete act.dataset.confirm; act.style.color = ''; }, 2500); }
  }
});
$('#grid').addEventListener('change', (e) => {
  if (e.target.dataset.act !== 'variant') return;
  const card = e.target.closest('.bcard');
  invoke('set_active', { slug: card.dataset.slug, variant: +e.target.value });
});

function renderActive() {
  const b = S.build;
  if (!b) { $('#activecard').innerHTML = `<div class="ib" style="margin:0;padding:12px"><span class="eyebrow">Aktív build</span><b style="color:var(--muted)">Nincs kiválasztva</b></div>`; return; }
  const v = b.variants[S.variantIndex] || b.variants[0];
  $('#activecard').innerHTML = `<div class="cv" style="${b.cover && H.imgOk(b.cover) ? `background-image:url('${esc(b.cover)}')` : ''}"></div>
    <div class="ib"><span class="eyebrow">Aktív build</span><b>${esc(b.name.replace(/^\[[^\]]+\]\s*/, ''))}</b>
      <div class="muted">${esc(v ? `${v.step}. lépés: ${v.title}${v.range ? ' · ' + v.range : ''}` : '')}</div>
      <div class="hk"><kbd>${esc(S.config.hotkeys.toggleOverlay)}</kbd> overlay a játékban</div></div>`;
}

// ---- Böngészés ----
function cachedList() {
  try { const c = JSON.parse(localStorage.getItem(LIST_CACHE_KEY)); if (c && Date.now() - c.t < 6 * 3600e3) return c.items; } catch {}
  return null;
}
async function loadList(force) {
  const c = !force && cachedList();
  if (c) { remote = c; renderChips(); renderRemote(); $('#lstatus').textContent = `${remote.length} build · gyorsítótárból`; return; }
  $('#reload').disabled = true;
  const seen = new Map();
  const paths = [['/poe-2/builds', null], ['/poe-2/starter-builds', null], ...CLASSES.map((k) => [`/poe-2/${k}-builds`, k])];
  if (!remote.length) $('#remote').innerHTML = Array(6).fill('<div class="skel"></div>').join('');
  let n = 0;
  for (const [p, cls] of paths) {
    n++;
    $('#lstatus').innerHTML = `<span class="spinner"></span>Lista letöltése a Mobalyticsről… (${n}/${paths.length})`;
    try {
      const items = await invoke('fetch_list', { path: p });
      for (const it of items) {
        const prev = seen.get(it.url);
        const merged = prev ? { ...prev, name: it.name.length > prev.name.length ? it.name : prev.name, image: prev.image || it.image } : { ...it, classes: [] };
        if (cls && !merged.classes.includes(cls)) merged.classes.push(cls);
        seen.set(it.url, merged);
      }
      remote = [...seen.values()];
      renderChips(); renderRemote();
    } catch { /* egy oldal hibája nem állítja meg a többit */ }
  }
  localStorage.setItem(LIST_CACHE_KEY, JSON.stringify({ t: Date.now(), items: remote }));
  $('#lstatus').textContent = `${remote.length} build`;
  $('#reload').disabled = false;
}
function renderChips() {
  const counts = {}; remote.forEach((r) => (r.classes || []).forEach((c) => { counts[c] = (counts[c] || 0) + 1; }));
  const chip = (k, label, n) => `<button class="fchip ${classFilter === k ? 'on' : ''}" data-c="${k}">${esc(label)}${n != null ? `<small>${n}</small>` : ''}</button>`;
  $('#classchips').innerHTML = chip('all', 'Mind', remote.length) + CLASSES.filter((c) => counts[c]).map((c) => chip(c, c[0].toUpperCase() + c.slice(1), counts[c])).join('');
}
function renderRemote() {
  if (!remote.length) return;
  const f = $('#filter').value.toLowerCase().trim();
  const have = new Set(S ? S.builds.map((b) => b.url) : []);
  const list = remote.filter((b) => (classFilter === 'all' || (b.classes || []).includes(classFilter)) && (!f || `${b.name} ${b.url}`.toLowerCase().includes(f)));
  $('#remote').innerHTML = list.map((b) => {
    const tag = (b.name.match(/^\[([^\]]+)\]/) || [])[1];
    const name = b.name.replace(/^\[[^\]]+\]\s*/, '') || b.url.split('/').pop().replace(/-/g, ' ');
    const state = busy.has(b.url) ? '<span class="spinner"></span>Letöltés' : have.has(b.url) ? `${icon('check')}Mentve` : `${icon('download')}Import`;
    return `<div class="rrow"><div class="thumb" style="${b.image && H.imgOk(b.image) ? `background-image:url('${esc(b.image)}')` : ''}"></div>
      <div class="tx"><b title="${esc(b.name)}">${esc(name)}</b>
        <div class="sub">${tag ? `<span class="chip blue">${esc(tag)}</span>` : ''}${(b.classes || []).map((c) => `<span class="chip">${esc(c)}</span>`).join('')}</div></div>
      <button class="btn sm ${have.has(b.url) ? 'done' : ''}" data-url="${esc(b.url)}" ${busy.has(b.url) ? 'disabled' : ''}>${state}</button></div>`;
  }).join('') || '<div class="empty bigempty">Nincs találat erre a szűrésre.</div>';
}
$('#classchips').addEventListener('click', (e) => { const c = e.target.closest('[data-c]'); if (c) { classFilter = c.dataset.c; renderChips(); renderRemote(); } });
$('#filter').addEventListener('input', renderRemote);
$('#reload').addEventListener('click', () => loadList(true));
$('#remote').addEventListener('click', (e) => { const b = e.target.closest('[data-url]'); if (b) doImport(b.dataset.url); });

// ---- Item teszt ----
const SAMPLE = `Item Class: Helmets\nRarity: Rare\nGrim Visage\nFace Mask\n--------\nEvasion Rating: 40\nEnergy Shield: 18\n--------\nRequires: Level 12\n--------\nItem Level: 22\n--------\n+22 to maximum Life\n+14% to Fire Resistance\n+9% to Cold Resistance\n+5% to Lightning Resistance`;
$('#sample').addEventListener('click', () => { $('#itemtext').value = SAMPLE; $('#evalbtn').click(); });
$('#evalbtn').addEventListener('click', async () => {
  const r = await invoke('evaluate_text', { text: $('#itemtext').value });
  $('#evalout').innerHTML = r ? evaluationHtml(r) : `<div class="empty"><h4>Ez nem item szöveg</h4><div>Az első sornak <code>Item Class: …</code>-nak kell lennie.</div></div>`;
});

// ---- Beállítások ----
const HK = [['toggleOverlay', 'Overlay ki/be'], ['nextTab', 'Következő fül'], ['markPassive', 'Következő passzív felvéve'], ['undoPassive', 'Passzív visszavonása'], ['openManager', 'Buildkezelő megnyitása']];
let draft = null;
let recording = null;
const kbdHtml = (acc) => (acc ? acc.split('+').map((k) => `<kbd>${esc(k)}</kbd>`).join('+') : '<span class="muted">nincs</span>');
function renderSettings() {
  if (!draft) draft = JSON.parse(JSON.stringify(S.config));
  $('#hotkeys').innerHTML = HK.map(([k, label]) => `<div class="hk"><span>${label}</span>
    <button class="hkbtn ${recording === k ? 'rec' : ''}" data-hk="${k}">${recording === k ? 'Nyomd le…' : kbdHtml(draft.hotkeys[k])}</button></div>`).join('');
  $('#itemcheck').checked = draft.itemCheckOnCopy;
  $('#popupsecs').value = draft.itemPopupSeconds;
  $('#opacity').value = draft.overlay.opacity;
  $('#opval').textContent = `${Math.round(draft.overlay.opacity * 100)}% – az overlay háttere`;
}
$('#hotkeys').addEventListener('click', (e) => { const b = e.target.closest('[data-hk]'); if (b) { recording = b.dataset.hk; renderSettings(); } });
window.addEventListener('keydown', (e) => {
  if (!recording) return;
  e.preventDefault();
  if (e.key === 'Escape') { recording = null; return renderSettings(); }
  if (['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) return;
  const key = e.code.startsWith('Key') ? e.code.slice(3) : e.code.startsWith('Digit') ? e.code.slice(5) : e.code;
  draft.hotkeys[recording] = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', key].filter(Boolean).join('+');
  recording = null; renderSettings();
});
$('#itemcheck').addEventListener('change', (e) => { draft.itemCheckOnCopy = e.target.checked; });
$('#popupsecs').addEventListener('input', (e) => { draft.itemPopupSeconds = Math.max(0, Math.min(60, +e.target.value || 0)); });
$('#opacity').addEventListener('input', (e) => { draft.overlay.opacity = +e.target.value; $('#opval').textContent = `${Math.round(draft.overlay.opacity * 100)}% – az overlay háttere`; });
$('#save').addEventListener('click', async () => {
  try { await invoke('save_settings', { config: draft }); draft = null; toast('Beállítások mentve'); }
  catch (e) { toast(errText(e), 'err'); }
});

// ---- Frissítés ----
const fmtMB = (n) => `${(n / 1048576).toFixed(1)} MB`;
function upStatus(html, kind = '') { const el = $('#upstatus'); el.className = `upstatus ${kind}`; el.innerHTML = html; }
function showUpdate(info) {
  $('#curver').textContent = info.current;
  $('#newver').textContent = info.available ? info.version : info.current;
  $('#updbadge').hidden = !info.available;
  $('#upinstall').hidden = !info.available;
  $('#upnotes').textContent = info.available && info.notes ? info.notes : '';
  if (info.available) upStatus(`${icon('download')}Elérhető az új verzió: <b>${esc(info.version)}</b>`, 'new');
  else upStatus(`${icon('check')}A legfrissebb verziót használod.`, 'ok');
}
$('#upcheck').addEventListener('click', async () => {
  const b = $('#upcheck'); b.disabled = true;
  upStatus('<span class="spinner"></span>Keresés a GitHubon…');
  try { showUpdate(await invoke('check_update')); }
  catch (e) { upStatus(`${icon('close')}${esc(errText(e))}`, 'err'); }
  finally { b.disabled = false; }
});
$('#upinstall').addEventListener('click', async () => {
  $('#upinstall').disabled = true; $('#upcheck').disabled = true;
  $('#upbar').hidden = false;
  upStatus('<span class="spinner"></span>Letöltés…');
  try { await invoke('install_update'); }
  catch (e) {
    upStatus(`${icon('close')}${esc(errText(e))}`, 'err');
    $('#upbar').hidden = true; $('#upinstall').disabled = false; $('#upcheck').disabled = false;
  }
});
listen('update-progress', (p) => {
  const bar = $('#upbar');
  if (p.stage === 'install') {
    bar.classList.add('ind');
    upStatus('<span class="spinner"></span>Telepítés… az app bezárul, majd újraindul. A haladásod megmarad.');
  } else if (p.total) {
    bar.classList.remove('ind'); $('#upfill').style.width = `${Math.min(100, (p.done / p.total) * 100)}%`;
    upStatus(`<span class="spinner"></span>Letöltés… ${fmtMB(p.done)} / ${fmtMB(p.total)}`);
  } else { bar.classList.add('ind'); upStatus(`<span class="spinner"></span>Letöltés… ${fmtMB(p.done)}`); }
});
listen('update-available', (info) => { showUpdate(info); toast(`Új verzió érhető el: ${info.version} – Frissítés menü`); });
invoke('app_version').then((v) => { $('#curver').textContent = v; });

// ---- állapot ----
function renderAll() {
  renderBuilds(); renderActive(); renderRemote();
  if (!recording && !$('#page-settings').classList.contains('on')) draft = null;
  renderSettings();
}
listen('state', (s) => { S = s; renderAll(); });
listen('toast', (t) => toast(t));
invoke('get_state').then((s) => { S = s; renderAll(); if (!s.builds.length) setTimeout(() => $('#url').focus(), 50); });
