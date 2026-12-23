//! OMA-DBClean core: READ-ONLY SQLite overlap analysis.
//! Never writes to, deletes, moves, or vacuums any database.
//! Databases are opened with SQLITE_OPEN_READ_ONLY + PRAGMA query_only.

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub phase: String,
    pub current: usize,
    pub total: usize,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub paths: Vec<String>,
    pub recursive: bool,
    pub count_rows: bool,
    pub date_range: bool,
    pub max_files: usize,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self { paths: vec![], recursive: true, count_rows: true, date_range: true, max_files: 5000 }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct TableInfo {
    pub name: String,
    pub kind: String,
    pub rows: Option<i64>,
    pub bytes: Option<i64>,
    pub columns: Vec<String>,
    pub indexes: Vec<String>,
    pub date_col: String,
    pub date_min: String,
    pub date_max: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct DbInfo {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub wal_bytes: u64,
    pub modified_unix: i64,
    pub page_size: i64,
    pub page_count: i64,
    pub freelist_pages: i64,
    pub journal_mode: String,
    pub tables: Vec<TableInfo>,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Candidate {
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub est_saving_bytes: i64,
    pub confidence: String, // high | medium | low
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Report {
    pub generated_unix: i64,
    pub dbs: Vec<DbInfo>,
    pub candidates: Vec<Candidate>,
    pub total_bytes: u64,
    pub total_tables: usize,
    pub scanned_files: usize,
    pub truncated: bool,
    pub warnings: Vec<String>,
}

fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn expand_home(p: &str) -> PathBuf {
    let t = p.trim();
    if t == "~" {
        if let Ok(h) = std::env::var("HOME") { return PathBuf::from(h); }
    }
    if let Some(rest) = t.strip_prefix("~/") {
        if let Ok(h) = std::env::var("HOME") { return PathBuf::from(h).join(rest); }
    }
    PathBuf::from(t)
}

fn is_sqlite_file(path: &Path) -> bool {
    let mut f = match fs::File::open(path) { Ok(f) => f, Err(_) => return false };
    let mut buf = [0u8; 16];
    if f.read_exact(&mut buf).is_err() { return false; }
    &buf == b"SQLite format 3\0"
}

fn candidate_ext(path: &Path) -> bool {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()) {
        Some(e) => matches!(e.as_str(), "db" | "sqlite" | "sqlite3" | "db3"),
        None => false,
    }
}

const SKIP_DIRS: &[&str] = &[".git", "target", "node_modules", ".cache", "__pycache__"];

fn collect(opts: &ScanOptions, cancel: &AtomicBool, out: &mut Vec<PathBuf>, scanned: &mut usize, truncated: &mut bool, warnings: &mut Vec<String>) {
    let mut stack: Vec<(PathBuf, usize)> = opts.paths.iter().map(|p| (expand_home(p), 0usize)).collect();
    while let Some((path, depth)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) { return; }
        if out.len() >= opts.max_files { *truncated = true; return; }
        let md = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) => { warnings.push(format!("{}: {}", path.display(), e)); continue; }
        };
        if md.file_type().is_symlink() { continue; }
        if md.is_file() {
            *scanned += 1;
            if (candidate_ext(&path) || md.len() > 0) && is_sqlite_file(&path) {
                out.push(path);
            }
            continue;
        }
        if md.is_dir() {
            if depth > 0 && !opts.recursive { continue; }
            if depth > 14 { continue; }
            let rd = match fs::read_dir(&path) {
                Ok(r) => r,
                Err(e) => { warnings.push(format!("{}: {}", path.display(), e)); continue; }
            };
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
                        if SKIP_DIRS.contains(&n) { continue; }
                    }
                }
                stack.push((p, depth + 1));
            }
        }
    }
}

fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn pragma_i64(conn: &Connection, name: &str) -> i64 {
    conn.query_row(&format!("PRAGMA {}", name), [], |r| r.get::<_, i64>(0)).unwrap_or(0)
}

fn fmt_value(v: &rusqlite::types::Value) -> String {
    use rusqlite::types::Value::*;
    match v {
        Null => String::new(),
        Integer(i) => i.to_string(),
        Real(f) => f.to_string(),
        Text(t) => t.chars().take(40).collect(),
        Blob(b) => format!("<blob {}B>", b.len()),
    }
}

fn analyze(path: &Path, opts: &ScanOptions, cancel: &AtomicBool) -> DbInfo {
    let mut info = DbInfo {
        path: path.display().to_string(),
        name: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        ..Default::default()
    };
    if let Ok(md) = fs::metadata(path) {
        info.bytes = md.len();
        info.modified_unix = md.modified().ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64).unwrap_or(0);
    }
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    info.wal_bytes = fs::metadata(&wal).map(|m| m.len()).unwrap_or(0);

    let conn = match Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) {
        Ok(c) => c,
        Err(e) => { info.error = format!("open failed: {}", e); return info; }
    };
    let _ = conn.execute_batch("PRAGMA query_only=ON; PRAGMA busy_timeout=3000;");
    info.page_size = pragma_i64(&conn, "page_size");
    info.page_count = pragma_i64(&conn, "page_count");
    info.freelist_pages = pragma_i64(&conn, "freelist_count");
    info.journal_mode = conn.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0)).unwrap_or_default();

    // Per-table bytes via dbstat when compiled in.
    let mut sizes: BTreeMap<String, i64> = BTreeMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT name, SUM(pgsize) FROM dbstat GROUP BY name") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
            for row in rows.flatten() { sizes.insert(row.0, row.1); }
        }
    }

    let mut objects: Vec<(String, String)> = Vec::new();
    match conn.prepare("SELECT type, name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY type, name") {
        Ok(mut stmt) => {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                for row in rows.flatten() { objects.push(row); }
            }
        }
        Err(e) => { info.error = format!("schema read failed: {}", e); return info; }
    }

    let mut index_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT tbl_name, name FROM sqlite_master WHERE type='index' AND name NOT LIKE 'sqlite_%'") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
            for row in rows.flatten() { index_map.entry(row.0).or_default().push(row.1); }
        }
    }

    for (kind, name) in objects {
        if cancel.load(Ordering::Relaxed) { break; }
        if kind != "table" && kind != "view" { continue; }
        let mut t = TableInfo { name: name.clone(), kind: kind.clone(), ..Default::default() };
        t.bytes = sizes.get(&name).copied();
        t.indexes = index_map.get(&name).cloned().unwrap_or_default();
        if let Ok(mut stmt) = conn.prepare(&format!("PRAGMA table_info({})", quote_ident(&name))) {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(1)) {
                for c in rows.flatten() { t.columns.push(c); }
            }
        }
        if opts.count_rows && kind == "table" {
            t.rows = conn.query_row(&format!("SELECT COUNT(*) FROM {}", quote_ident(&name)), [], |r| r.get::<_, i64>(0)).ok();
        }
        if opts.date_range && kind == "table" {
            let date_col = t.columns.iter().find(|c| {
                let l = c.to_ascii_lowercase();
                l.contains("date") || l.contains("time") || l.contains("created") || l.contains("updated")
                    || l.ends_with("_at") || l.ends_with("_dt") || l == "day" || l == "ymd"
            }).cloned();
            if let Some(col) = date_col {
                let sql = format!("SELECT MIN({0}), MAX({0}) FROM {1}", quote_ident(&col), quote_ident(&name));
                if let Ok((mn, mx)) = conn.query_row(&sql, [], |r| {
                    Ok((r.get::<_, rusqlite::types::Value>(0)?, r.get::<_, rusqlite::types::Value>(1)?))
                }) {
                    t.date_col = col;
                    t.date_min = fmt_value(&mn);
                    t.date_max = fmt_value(&mx);
                }
            }
        }
        info.tables.push(t);
    }
    info.tables.sort_by(|a, b| b.bytes.unwrap_or(0).cmp(&a.bytes.unwrap_or(0)));
    info
}

fn backup_like(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    ["backup", ".bak", "copy", "old", "복사", "백업"].iter().any(|k| l.contains(k))
        || l.chars().filter(|c| c.is_ascii_digit()).count() >= 8
}


// Known table classes from the 2026-12-23 source audit (sqlite/ifonly/apt/treemap/musenews
// sources vs report.zip). Preview only: this program never deletes or modifies anything.
// (table, kind, confidence, reason)
const KNOWN_TABLES: &[(&str, &str, &str, &str)] = &[
    ("asset_caps", "unused-table", "high", "No source reads or writes this table."),
    ("asset_quotes", "unused-table", "high", "No SQL uses this table; only an admin note says it is not connected yet."),
    ("naver_daily_backup", "collect-only", "high", "Manual Naver daily-bar backup; collected but never read by screens or reflection. See naver_backup_done."),
    ("krx_base_info_backup", "collect-only", "high", "KRX base-info backup rows are inserted but never read."),
    ("asset_distributions_removed", "collect-only", "high", "Removed distribution rows are archived here and never read back."),
    ("realtime_quotes", "collect-only", "medium", "Realtime quote history is inserted and pruned; screens read realtime_latest instead."),
    ("krx_etf_finder_master", "collect-only", "medium", "ETF finder master rows are inserted but no source reads them."),
    ("raw_trade", "collect-only", "high", "apt collects the plain trade API here, but deal is built from raw_trade_dev + raw_rent only."),
    ("asset_daily_bars_replaced", "archive-table", "medium", "Old daily bars replaced by refetch are archived here; only a verify test reads it. Retention decision."),
    ("krx_daily_backup", "retention-table", "medium", "KRX backup IS read (reflection, adjustment, market cap). Do not drop; consider a retention window."),
    ("asset_technicals", "retention-table", "low", "Derived indicators, recomputable from daily bars. Retention/recompute decision, not unused."),
    ("etf_source_raw", "retention-table", "low", "Raw ETF source JSON is read by detail screens; older raw payloads are a retention candidate."),
    ("ai_realtime_current", "retention-table", "low", "Read by dash/ETF views but abnormally large for its row count; check large JSON columns."),
    ("raw_rent", "retention-table", "low", "apt raw rent source for deal; keep while rebuilds are needed, retention window candidate."),
    ("raw_trade_dev", "retention-table", "low", "apt raw trade source for deal; keep while rebuilds are needed, retention window candidate."),
    ("listing", "retention-table", "low", "apt listing snapshots accumulate by date; retention window candidate."),
];

fn build_candidates(dbs: &[DbInfo]) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();

    // 1) Same table name across databases (collection overlap estimate).
    let mut by_table: BTreeMap<String, Vec<(&DbInfo, &TableInfo)>> = BTreeMap::new();
    for db in dbs {
        for t in &db.tables {
            if t.kind == "table" {
                by_table.entry(t.name.to_ascii_lowercase()).or_default().push((db, t));
            }
        }
    }
    for (name, hits) in &by_table {
        let distinct: BTreeSet<&str> = hits.iter().map(|(d, _)| d.path.as_str()).collect();
        if distinct.len() < 2 { continue; }
        let total_bytes: i64 = hits.iter().map(|(_, t)| t.bytes.unwrap_or(0)).sum();
        let max_bytes: i64 = hits.iter().map(|(_, t)| t.bytes.unwrap_or(0)).max().unwrap_or(0);
        let sigs: BTreeSet<String> = hits.iter().map(|(_, t)| t.columns.join(",").to_ascii_lowercase()).collect();
        let rows: Vec<i64> = hits.iter().filter_map(|(_, t)| t.rows).collect();
        let rows_close = rows.len() == hits.len() && !rows.is_empty() && {
            let mx = *rows.iter().max().unwrap() as f64;
            let mn = *rows.iter().min().unwrap() as f64;
            mx == 0.0 || (mx - mn) / mx <= 0.05
        };
        let confidence = if sigs.len() == 1 && rows_close { "high" }
            else if sigs.len() == 1 { "medium" } else { "low" };
        out.push(Candidate {
            kind: "table-overlap".into(),
            title: format!("table '{}' in {} databases", name, distinct.len()),
            detail: format!("same columns: {}, rows close: {}. If one copy is kept, the rest is a cleanup candidate (upper-bound estimate).",
                sigs.len() == 1, rows_close),
            est_saving_bytes: (total_bytes - max_bytes).max(0),
            confidence: confidence.into(),
            items: hits.iter().map(|(d, t)| format!("{} :: {} (rows {}, bytes {})",
                d.path, t.name,
                t.rows.map(|r| r.to_string()).unwrap_or_else(|| "?".into()),
                t.bytes.map(|b| b.to_string()).unwrap_or_else(|| "?".into()))).collect(),
        });
    }

    // 2) Same basename / same size + same table set.
    let mut by_name: BTreeMap<String, Vec<&DbInfo>> = BTreeMap::new();
    for db in dbs { by_name.entry(db.name.to_ascii_lowercase()).or_default().push(db); }
    for (name, hits) in &by_name {
        if hits.len() < 2 { continue; }
        let total: i64 = hits.iter().map(|d| d.bytes as i64).sum();
        let max: i64 = hits.iter().map(|d| d.bytes as i64).max().unwrap_or(0);
        out.push(Candidate {
            kind: "same-name".into(),
            title: format!("database file '{}' found {} times", name, hits.len()),
            detail: "Same file name in several places. Check which one the program actually opens.".into(),
            est_saving_bytes: (total - max).max(0),
            confidence: "medium".into(),
            items: hits.iter().map(|d| format!("{} ({} bytes)", d.path, d.bytes)).collect(),
        });
    }

    // 3) Per-database candidates.
    for db in dbs {
        let reclaim = db.freelist_pages.saturating_mul(db.page_size);
        if reclaim > 10 * 1024 * 1024 {
            out.push(Candidate {
                kind: "freelist".into(),
                title: format!("{}: free pages inside file", db.name),
                detail: format!("{} free pages. VACUUM could shrink the file (preview only here; not run).", db.freelist_pages),
                est_saving_bytes: reclaim,
                confidence: "high".into(),
                items: vec![db.path.clone()],
            });
        }
        if db.wal_bytes > 100 * 1024 * 1024 {
            out.push(Candidate {
                kind: "wal".into(),
                title: format!("{}: large WAL file", db.name),
                detail: "WAL side file is large. A checkpoint by the owning program would fold it back.".into(),
                est_saving_bytes: db.wal_bytes as i64,
                confidence: "medium".into(),
                items: vec![format!("{}-wal ({} bytes)", db.path, db.wal_bytes)],
            });
        }
        if backup_like(&db.name) {
            out.push(Candidate {
                kind: "backup-like".into(),
                title: format!("{}: looks like a backup/copy", db.name),
                detail: "File name suggests a backup or dated copy. Confirm it is still needed.".into(),
                est_saving_bytes: db.bytes as i64,
                confidence: "low".into(),
                items: vec![db.path.clone()],
            });
        }
        let empty: Vec<&TableInfo> = db.tables.iter().filter(|t| t.kind == "table" && t.rows == Some(0)).collect();
        if empty.len() >= 5 {
            out.push(Candidate {
                kind: "empty-tables".into(),
                title: format!("{}: {} empty tables", db.name, empty.len()),
                detail: "Empty tables cost little space but show unused schema/collection paths.".into(),
                est_saving_bytes: 0,
                confidence: "low".into(),
                items: empty.iter().take(30).map(|t| format!("{} :: {}", db.path, t.name)).collect(),
            });
        }
    }

    // 4) Known unused / collect-only / archive / retention tables (source audit 2026-12-23).
    for db in dbs {
        for t in &db.tables {
            if t.kind != "table" { continue; }
            let lname = t.name.to_ascii_lowercase();
            if let Some((_, kind, conf, reason)) = KNOWN_TABLES.iter().find(|(n, _, _, _)| *n == lname) {
                out.push(Candidate {
                    kind: kind.to_string(),
                    title: format!("{} :: {} ({})", db.name, t.name, kind),
                    detail: reason.to_string(),
                    est_saving_bytes: if *kind == "retention-table" { 0 } else { t.bytes.unwrap_or(0) },
                    confidence: conf.to_string(),
                    items: vec![format!("{} :: {} (rows {}, bytes {})", db.path, t.name,
                        t.rows.map(|r| r.to_string()).unwrap_or_else(|| "?".into()),
                        t.bytes.map(|b| b.to_string()).unwrap_or_else(|| "?".into()))],
                });
            }
        }
    }

    out.sort_by(|a, b| b.est_saving_bytes.cmp(&a.est_saving_bytes));
    out
}

pub fn scan<F: FnMut(Progress)>(opts: &ScanOptions, cancel: &AtomicBool, mut progress: F) -> Report {
    let mut warnings = Vec::new();
    let mut files: Vec<PathBuf> = Vec::new();
    let mut scanned = 0usize;
    let mut truncated = false;
    progress(Progress { phase: "collect".into(), current: 0, total: 0, message: "Collecting database files…".into() });
    collect(opts, cancel, &mut files, &mut scanned, &mut truncated, &mut warnings);
    files.sort();
    files.dedup();
    if truncated {
        warnings.push(format!("Stopped at {} database files (limit). Narrow the folders to see the rest.", opts.max_files));
    }
    let total = files.len();
    let mut dbs = Vec::new();
    for (i, f) in files.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            warnings.push("Cancelled by user. Partial result.".into());
            break;
        }
        progress(Progress { phase: "analyze".into(), current: i + 1, total, message: f.display().to_string() });
        dbs.push(analyze(f, opts, cancel));
    }
    dbs.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    let candidates = build_candidates(&dbs);
    Report {
        generated_unix: now_unix(),
        total_bytes: dbs.iter().map(|d| d.bytes + d.wal_bytes).sum(),
        total_tables: dbs.iter().map(|d| d.tables.len()).sum(),
        dbs,
        candidates,
        scanned_files: scanned,
        truncated,
        warnings,
    }
}
