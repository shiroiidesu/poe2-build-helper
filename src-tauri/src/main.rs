#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod annotate;
mod itemcheck;
mod model;
mod normalize;
mod scraper;
mod store;
mod update;

use model::ListEntry;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use store::{Config, Snapshot, Store};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_opener::OpenerExt;

#[derive(Clone, Copy, Debug)]
enum Action { ToggleOverlay, NextTab, MarkPassive, UndoPassive, OpenManager }

struct Core {
    store: Mutex<Store>,
    shortcuts: Mutex<Vec<(u32, Action)>>,
    popup_gen: AtomicU64,
    popup_active: AtomicBool,
    was_visible: AtomicBool,
    move_gen: AtomicU64,
}

fn core(app: &AppHandle) -> &Core { app.state::<Core>().inner() }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

fn push_state(app: &AppHandle) {
    let snap = core(app).store.lock().unwrap().snapshot();
    let _ = app.emit("state", snap);
}

fn overlay(app: &AppHandle) -> Option<WebviewWindow> { app.get_webview_window("overlay") }

fn show_overlay(app: &AppHandle) {
    if let Some(w) = overlay(app) {
        if !w.is_visible().unwrap_or(false) { let _ = w.show(); }
    }
}

fn toggle_overlay(app: &AppHandle) {
    if let Some(w) = overlay(app) {
        if w.is_visible().unwrap_or(false) { let _ = w.hide(); } else { let _ = w.show(); }
    }
}

fn show_manager_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

// ---------------- Gyorsbillentyűk ----------------
fn register_hotkeys(app: &AppHandle) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let hk = core(app).store.lock().unwrap().config.hotkeys.clone();
    let list = [
        (hk.toggle_overlay, Action::ToggleOverlay),
        (hk.next_tab, Action::NextTab),
        (hk.mark_passive, Action::MarkPassive),
        (hk.undo_passive, Action::UndoPassive),
        (hk.open_manager, Action::OpenManager),
    ];
    let mut map = vec![];
    let mut errors = vec![];
    for (acc, action) in list {
        if acc.trim().is_empty() { continue; }
        match acc.parse::<Shortcut>() {
            Ok(sc) => match gs.register(sc) {
                Ok(_) => map.push((sc.id(), action)),
                Err(e) => errors.push(format!("{acc}: {e}")),
            },
            Err(e) => errors.push(format!("{acc}: {e}")),
        }
    }
    *core(app).shortcuts.lock().unwrap() = map;
    if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
}

fn on_hotkey(app: &AppHandle, sc: &Shortcut) {
    let action = core(app).shortcuts.lock().unwrap().iter().find(|(id, _)| *id == sc.id()).map(|(_, a)| *a);
    match action {
        Some(Action::ToggleOverlay) => toggle_overlay(app),
        Some(Action::NextTab) => { show_overlay(app); let _ = app.emit_to("overlay", "cmd", serde_json::json!({"type": "nextTab"})); }
        Some(Action::MarkPassive) | Some(Action::UndoPassive) => {
            core(app).store.lock().unwrap().mark_passive(matches!(action, Some(Action::UndoPassive)));
            push_state(app);
            show_overlay(app);
            let _ = app.emit_to("overlay", "cmd", serde_json::json!({"type": "tab", "tab": "passives"}));
        }
        Some(Action::OpenManager) => show_manager_window(app),
        None => {}
    }
}

// ---------------- Clipboard (Ctrl+C a játékban) ----------------
// A Windows clipboard sorszámát figyeljük (szinte ingyenes hívás), szöveget csak változáskor olvasunk.
fn clipboard_seq() -> u32 { unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() } }

fn start_clipboard_watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut cb = arboard::Clipboard::new().ok();
        let mut last = clipboard_seq();
        loop {
            std::thread::sleep(Duration::from_millis(40));
            let seq = clipboard_seq();
            if seq == last { continue; }
            last = seq;
            if !core(&app).store.lock().unwrap().config.item_check_on_copy { continue; }
            // A játék (vagy más program) épp foghatja a vágólapot – pár rövid újrapróbálás
            let mut text = None;
            for attempt in 0..6 {
                if cb.is_none() { cb = arboard::Clipboard::new().ok(); }
                match cb.as_mut().map(|c| c.get_text()) {
                    Some(Ok(t)) => { text = Some(t); break; }
                    Some(Err(arboard::Error::ContentNotAvailable)) => break, // nem szöveg (pl. kép)
                    _ => { cb = None; if attempt < 5 { std::thread::sleep(Duration::from_millis(20)); } }
                }
            }
            let Some(text) = text else { continue };
            if !text.contains("Item Class:") { continue; }
            handle_item_text(&app, &text);
        }
    });
}

fn handle_item_text(app: &AppHandle, text: &str) {
    let (result, secs) = {
        let st = core(app).store.lock().unwrap();
        (itemcheck::evaluate_in(text, st.active_build(), st.active_variant()), st.config.item_popup_seconds)
    };
    let Some(result) = result else { return };
    let c = core(app);
    if !c.popup_active.swap(true, Ordering::SeqCst) {
        c.was_visible.store(overlay(app).and_then(|w| w.is_visible().ok()).unwrap_or(false), Ordering::SeqCst);
    }
    let _ = app.emit_to("overlay", "item", &result);
    show_overlay(app);
    let gen = c.popup_gen.fetch_add(1, Ordering::SeqCst) + 1;
    if secs == 0 { return; }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(secs));
        let c = core(&app);
        if c.popup_gen.load(Ordering::SeqCst) != gen { return; }
        c.popup_active.store(false, Ordering::SeqCst);
        let _ = app.emit_to("overlay", "cmd", serde_json::json!({"type": "itemTimeout"}));
        if !c.was_visible.load(Ordering::SeqCst) {
            if let Some(w) = overlay(&app) { let _ = w.hide(); }
        }
    });
}

// ---------------- Parancsok ----------------
#[tauri::command]
fn get_state(app: AppHandle) -> Snapshot { core(&app).store.lock().unwrap().snapshot() }

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportResult { slug: String, name: String, variants: usize, millis: u128 }

#[tauri::command]
async fn import_build(app: AppHandle, url: String) -> Result<ImportResult, String> {
    let t0 = std::time::Instant::now();
    let url = scraper::normalize_url(&url)?;
    let raw = scraper::fetch_build_json(&app, &url).await?;
    if let Ok(d) = std::env::var("POE2BH_DUMP_DIR") { let _ = std::fs::write(std::path::Path::new(&d).join("raw.json"), &raw); }
    let doc: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let b = normalize::normalize(&doc, &url, now())?;
    let res = ImportResult { slug: b.slug.clone(), name: b.name.clone(), variants: b.variants.len(), millis: t0.elapsed().as_millis() };
    core(&app).store.lock().unwrap().put_build(b);
    push_state(&app);
    Ok(res)
}

#[tauri::command]
async fn fetch_list(app: AppHandle, path: String) -> Result<Vec<ListEntry>, String> {
    let raw = scraper::fetch_list_json(&app, &path).await?;
    serde_json::from_str(&raw).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_build(app: AppHandle, slug: String) { core(&app).store.lock().unwrap().delete_build(&slug); push_state(&app); }

#[tauri::command]
fn set_active(app: AppHandle, slug: String, variant: usize) {
    { let mut s = core(&app).store.lock().unwrap(); s.state.active_slug = Some(slug); s.state.active_variant = variant; s.save_state(); }
    push_state(&app);
}

#[tauri::command]
fn set_variant(app: AppHandle, index: usize) {
    { let mut s = core(&app).store.lock().unwrap(); s.state.active_variant = index; s.save_state(); }
    push_state(&app);
}

#[tauri::command]
fn set_gems(app: AppHandle, keys: Vec<String>, on: Option<bool>) { core(&app).store.lock().unwrap().set_gems(keys, on); push_state(&app); }

#[tauri::command]
fn toggle_passive(app: AppHandle, slug: String) { core(&app).store.lock().unwrap().toggle_passive(slug); push_state(&app); }

#[tauri::command]
fn mark_passive(app: AppHandle, undo: bool) { core(&app).store.lock().unwrap().mark_passive(undo); push_state(&app); }

#[tauri::command]
fn reset_progress(app: AppHandle) {
    { let mut s = core(&app).store.lock().unwrap(); if let Some(k) = s.progress_key() { s.state.progress.remove(&k); s.save_state(); } }
    push_state(&app);
}

#[tauri::command]
fn evaluate_text(app: AppHandle, text: String) -> Option<itemcheck::Evaluation> {
    let st = core(&app).store.lock().unwrap();
    itemcheck::evaluate_in(&text, st.active_build(), st.active_variant())
}

#[tauri::command]
fn open_build_page(app: AppHandle, url: Option<String>) {
    let url = url.or_else(|| core(&app).store.lock().unwrap().active_build().map(|b| b.url.clone()));
    // Csak a build oldala, videók (YouTube/Twitch) és a hivatalos trade oldal nyitható meg
    if let Some(u) = url.filter(|u| normalize::allowed_link(u)) { let _ = app.opener().open_url(u, None::<&str>); }
}

#[tauri::command]
fn hide_overlay(app: AppHandle) { if let Some(w) = overlay(&app) { let _ = w.hide(); } }

#[tauri::command]
fn show_manager(app: AppHandle) { show_manager_window(&app); }

#[tauri::command]
fn save_settings(app: AppHandle, config: Config) -> Result<(), String> {
    let opacity = config.overlay.opacity;
    {
        let mut s = core(&app).store.lock().unwrap();
        let ov = s.config.overlay.clone(); // pozíciót/méretet az ablak kezeli
        s.config = config;
        s.config.overlay = store::OverlayCfg { opacity: opacity.clamp(0.5, 1.0), ..ov };
        s.save_config();
    }
    let r = register_hotkeys(&app);
    push_state(&app);
    r.map_err(|e| format!("Néhány gyorsbillentyűt nem sikerült beállítani: {e}"))
}

#[tauri::command]
fn win_action(window: tauri::Window, action: String) {
    let _ = match action.as_str() {
        "minimize" => window.minimize(),
        "maximize" => if window.is_maximized().unwrap_or(false) { window.unmaximize() } else { window.maximize() },
        _ => window.hide(),
    };
}

#[tauri::command]
fn scrape_result(app: AppHandle, id: String, ok: bool, payload: String) {
    app.state::<scraper::Pending>().resolve(&id, if ok { Ok(payload) } else { Err(payload) });
}

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<update::UpdateInfo, String> { update::check(&app).await }

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> { update::install(&app).await }

#[tauri::command]
fn app_version(app: AppHandle) -> String { app.package_info().version.to_string() }

/// Régebbi formátumú buildek (pl. magyarázatok nélkül) csendes újratöltése a háttérben.
/// A haladás (kipipált passzívok) variáns-azonosító szerint van tárolva, így megmarad.
fn refresh_old_builds(app: &AppHandle) {
    let urls: Vec<String> = core(app).store.lock().unwrap().builds.values()
        .filter(|b| b.schema < model::SCHEMA).map(|b| b.url.clone()).collect();
    if urls.is_empty() { return; }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for url in urls {
            match import_build(app.clone(), url.clone()).await {
                Ok(_) => { let _ = app.emit("toast", format!("Build frissítve: magyarázatok és sorrend betöltve")); }
                Err(e) => eprintln!("refresh {url}: {e}"),
            }
        }
    });
}

// ---------------- Ablakok ----------------
fn build_windows(app: &AppHandle) -> tauri::Result<()> {
    let ov = core(app).store.lock().unwrap().config.overlay.clone();
    let (mut x, y) = (ov.x.unwrap_or(-1.0), ov.y.unwrap_or(110.0));
    if ov.x.is_none() {
        if let Ok(Some(m)) = app.primary_monitor() {
            x = m.size().width as f64 / m.scale_factor() - ov.width - 24.0;
        } else { x = 1400.0; }
    }
    let overlay = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("PoE2 Build Helper – Overlay")
        .inner_size(ov.width, ov.height)
        .min_inner_size(320.0, 360.0)
        .position(x, y)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build()?;
    let handle = app.clone();
    overlay.on_window_event(move |e| {
        if matches!(e, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
            // Pozíció mentése, 600 ms-os késleltetéssel (húzás közben nem írunk lemezre)
            let c = core(&handle);
            let gen = c.move_gen.fetch_add(1, Ordering::SeqCst) + 1;
            let h = handle.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(600));
                let c = core(&h);
                if c.move_gen.load(Ordering::SeqCst) != gen { return; }
                let Some(w) = overlay_win(&h) else { return };
                let sf = w.scale_factor().unwrap_or(1.0);
                if let (Ok(p), Ok(s)) = (w.outer_position(), w.inner_size()) {
                    let mut st = c.store.lock().unwrap();
                    st.config.overlay.x = Some(p.x as f64 / sf);
                    st.config.overlay.y = Some(p.y as f64 / sf);
                    st.config.overlay.width = s.width as f64 / sf;
                    st.config.overlay.height = s.height as f64 / sf;
                    st.save_config();
                }
            });
        }
    });

    let main = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("PoE2 Build Helper")
        .inner_size(1180.0, 760.0)
        .min_inner_size(900.0, 600.0)
        .decorations(false)
        .center()
        .visible(false)
        .build()?;
    let m2 = main.clone();
    main.on_window_event(move |e| {
        if let WindowEvent::CloseRequested { api, .. } = e { api.prevent_close(); let _ = m2.hide(); }
    });
    Ok(())
}
fn overlay_win(app: &AppHandle) -> Option<WebviewWindow> { overlay(app) }

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Buildkezelő megnyitása", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Overlay ki/be", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Kilépés", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &PredefinedMenuItem::separator(app)?, &quit])?;
    TrayIconBuilder::with_id("tray")
        .icon(app.default_window_icon().cloned().expect("ikon"))
        .tooltip("PoE2 Build Helper")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show_manager_window(app),
            "toggle" => toggle_overlay(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_manager_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new()
            .with_handler(|app, sc, ev| if ev.state() == ShortcutState::Pressed { on_hotkey(app, sc) })
            .build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(scraper::Pending::default())
        .manage(update::Pending::default())
        .invoke_handler(tauri::generate_handler![
            get_state, import_build, fetch_list, delete_build, set_active, set_variant, toggle_passive, set_gems,
            mark_passive, reset_progress, evaluate_text, open_build_page, hide_overlay, show_manager,
            save_settings, win_action, scrape_result, check_update, install_update, app_version
        ])
        .setup(|app| {
            let dir = match std::env::var("POE2BH_DATA_DIR") {
                Ok(d) => d.into(),
                // A felhasználói profil gyökerében tároljuk: ezt a Windows csomagolt-app
                // virtualizációja nem érinti (az AppData-t igen), így bárhonnan indítva
                // ugyanazt az adatot látja az app.
                Err(_) => {
                    let d = app.path().home_dir()?.join(".poe2-build-helper");
                    if let Ok(old) = app.path().app_data_dir() { store::migrate(&old.join("data"), &d); }
                    d
                }
            };
            let store = Store::load(dir);
            let has_build = store.active_build().is_some();
            app.manage(Core {
                store: Mutex::new(store),
                shortcuts: Mutex::new(vec![]),
                popup_gen: AtomicU64::new(0),
                popup_active: AtomicBool::new(false),
                was_visible: AtomicBool::new(false),
                move_gen: AtomicU64::new(0),
            });
            let h = app.handle().clone();
            build_windows(&h)?;
            build_tray(&h)?;
            if let Err(e) = register_hotkeys(&h) { eprintln!("hotkey: {e}"); }
            start_clipboard_watch(h.clone());
            let args: Vec<String> = std::env::args().collect();
            if !has_build || args.iter().any(|a| a == "--manager") { show_manager_window(&h); }
            if args.iter().any(|a| a == "--overlay") { show_overlay(&h); }
            // Teszteléshez / szkripteléshez: --import <link> [--exit]
            refresh_old_builds(&h);
            if std::env::var("POE2BH_DATA_DIR").is_err() { update::check_on_start(&h); }
            if let Some(i) = args.iter().position(|a| a == "--import") {
                let url = args.get(i + 1).cloned().unwrap_or_default();
                let exit = args.iter().any(|a| a == "--exit");
                let h2 = h.clone();
                tauri::async_runtime::spawn(async move {
                    let res = import_build(h2.clone(), url.clone()).await;
                    let line = match &res {
                        Ok(r) => format!("OK {} | {} | {} variáns | {} ms\n", url, r.name, r.variants, r.millis),
                        Err(e) => format!("ERR {} | {}\n", url, e),
                    };
                    let log = h2.path().home_dir().map(|d| d.join(".poe2-build-helper").join("import.log")).ok();
                    if let Some(p) = std::env::var("POE2BH_DATA_DIR").ok().map(|d| std::path::PathBuf::from(d).join("import.log")).or(log) {
                        use std::io::Write;
                        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = f.write_all(line.as_bytes()); }
                    }
                    if exit { h2.exit(if res.is_ok() { 0 } else { 1 }); }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("PoE2 Build Helper indítási hiba");
}
