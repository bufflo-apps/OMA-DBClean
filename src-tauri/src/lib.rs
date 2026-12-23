use omadbclean_core::{scan, Progress, Report, ScanOptions};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{Emitter, State};

struct AppState {
    cancel: Arc<AtomicBool>,
}

#[tauri::command]
async fn scan_dbs(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
    recursive: bool,
    count_rows: bool,
    date_range: bool,
) -> Result<Report, String> {
    state.cancel.store(false, Ordering::Relaxed);
    let cancel = state.cancel.clone();
    let opts = ScanOptions { paths, recursive, count_rows, date_range, max_files: 5000 };
    tauri::async_runtime::spawn_blocking(move || {
        scan(&opts, &cancel, |p: Progress| {
            let _ = app.emit("scan-progress", &p);
        })
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn cancel_scan(state: State<'_, AppState>) {
    state.cancel.store(true, Ordering::Relaxed);
}

/// Writes ONLY the report file the user asked for. Never touches a database.
#[tauri::command]
fn save_report(path: String, content: String) -> Result<String, String> {
    let p = omadbclean_core::expand_home(&path);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&p, content).map_err(|e| e.to_string())?;
    Ok(p.display().to_string())
}

pub fn run() {
    tauri::Builder::default()
        .manage(AppState { cancel: Arc::new(AtomicBool::new(false)) })
        .invoke_handler(tauri::generate_handler![scan_dbs, cancel_scan, save_report])
        .run(tauri::generate_context!())
        .expect("error while running OMA-DBClean");
}
