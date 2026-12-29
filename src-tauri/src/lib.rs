use omadbclean_core::{
    clear_cache, diff_snapshot_json, scan, IntegrityMode, Progress, Report, ScanOptions,
    Snapshot, SnapshotDiff,
};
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
    workers: usize,
    use_cache: bool,
    hash_duplicates: bool,
    integrity: String,
    index_analysis: bool,
) -> Result<Report, String> {
    state.cancel.store(false, Ordering::Relaxed);
    let cancel = state.cancel.clone();
    let opts = ScanOptions {
        paths,
        recursive,
        count_rows,
        date_range,
        max_files: 5000,
        workers,
        use_cache,
        cache_path: None,
        hash_duplicates,
        integrity: IntegrityMode::from_str(&integrity),
        index_analysis,
    };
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

/// Deletes only this app's own scan-cache file. Never touches a database.
#[tauri::command]
fn clear_scan_cache() -> Result<String, String> {
    clear_cache(None)
}

/// Writes ONLY the text file the user asked for (report / snapshot / SQL).
/// Never touches a database, and never executes the SQL it saves.
#[tauri::command]
fn save_text_file(path: String, content: String) -> Result<String, String> {
    let p = omadbclean_core::expand_home(&path);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&p, content).map_err(|e| e.to_string())?;
    Ok(p.display().to_string())
}

/// Kept for compatibility: same as save_text_file.
#[tauri::command]
fn save_report(path: String, content: String) -> Result<String, String> {
    save_text_file(path, content)
}

/// Reads a snapshot JSON file the user picked, for comparison only.
#[tauri::command]
fn load_text_file(path: String) -> Result<String, String> {
    let p = omadbclean_core::expand_home(&path);
    std::fs::read_to_string(&p).map_err(|e| format!("{}: {}", p.display(), e))
}

#[tauri::command]
fn compare_snapshot(old_json: String, new_snapshot: Snapshot) -> Result<SnapshotDiff, String> {
    diff_snapshot_json(&old_json, &new_snapshot)
}

pub fn run() {
    tauri::Builder::default()
        .manage(AppState { cancel: Arc::new(AtomicBool::new(false)) })
        .invoke_handler(tauri::generate_handler![
            scan_dbs,
            cancel_scan,
            clear_scan_cache,
            save_text_file,
            save_report,
            load_text_file,
            compare_snapshot
        ])
        .run(tauri::generate_context!())
        .expect("error while running OMA-DBClean");
}
