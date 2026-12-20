//! Frissítés a GitHub Releases-ből (aláírt csomagok, tauri-plugin-updater).
//!
//! A telepítő ugyanabba a mappába telepíti az új verziót, az előzőt lecseréli.
//! A felhasználói adatok (`%USERPROFILE%\.poe2-build-helper`) a programmappán kívül
//! vannak, így a buildek és a haladás érintetlenek maradnak.

use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Default)]
pub struct Pending(pub Mutex<Option<Update>>);

#[derive(Serialize, Clone)]
pub struct UpdateInfo {
    pub current: String,
    pub available: bool,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub date: Option<String>,
}

#[derive(Serialize, Clone)]
struct Progress { done: u64, total: Option<u64>, stage: &'static str }

pub async fn check(app: &AppHandle) -> Result<UpdateInfo, String> {
    let current = app.package_info().version.to_string();
    let upd = app.updater().map_err(|e| e.to_string())?
        .check().await.map_err(|e| format!("Nem sikerült elérni a GitHubot: {e}"))?;
    let info = UpdateInfo {
        current,
        available: upd.is_some(),
        version: upd.as_ref().map(|u| u.version.clone()),
        notes: upd.as_ref().and_then(|u| u.body.clone()),
        date: upd.as_ref().and_then(|u| u.date.map(|d| d.to_string())),
    };
    *app.state::<Pending>().0.lock().unwrap() = upd;
    Ok(info)
}

pub async fn install(app: &AppHandle) -> Result<(), String> {
    let upd = app.state::<Pending>().0.lock().unwrap().take();
    let upd = match upd {
        Some(u) => u,
        None => {
            check(app).await?;
            app.state::<Pending>().0.lock().unwrap().take().ok_or("Nincs új verzió.")?
        }
    };
    let mut done = 0u64;
    let h = app.clone();
    let bytes = upd.download(
        move |chunk, total| {
            done += chunk as u64;
            let _ = h.emit("update-progress", Progress { done, total, stage: "download" });
        },
        || {},
    ).await.map_err(|e| format!("Letöltési hiba: {e}"))?;
    let _ = app.emit("update-progress", Progress { done: 0, total: None, stage: "install" });
    // Windows-on ez elindítja a telepítőt (passzív mód, újraindítással) és kilép az appból.
    upd.install(bytes).map_err(|e| format!("Telepítési hiba: {e}"))?;
    app.restart();
}

/// Induláskor csendben ellenőriz; ha van új verzió, jelez a felületnek.
pub fn check_on_start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(6)).await;
        if let Ok(info) = check(&app).await {
            if info.available { let _ = app.emit("update-available", info); }
        }
    });
}
