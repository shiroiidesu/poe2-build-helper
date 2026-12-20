const COMMANDS: &[&str] = &[
    "get_state", "import_build", "fetch_list", "delete_build", "set_active", "set_variant",
    "toggle_passive", "set_gems", "mark_passive", "reset_progress", "evaluate_text", "open_build_page",
    "hide_overlay", "show_manager", "save_settings", "win_action", "scrape_result", "check_update", "install_update", "app_version",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri build failed");
}
