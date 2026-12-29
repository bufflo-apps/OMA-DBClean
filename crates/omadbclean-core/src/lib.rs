//! OMA-DBClean core: READ-ONLY SQLite overlap / duplicate analysis.
//!
//! Never writes to, deletes, moves, or vacuums any database. Databases are
//! opened with SQLITE_OPEN_READ_ONLY + PRAGMA query_only. The only files this
//! crate ever writes are its own scan cache (under the user cache dir, never
//! next to a database) when the caller enables the cache. Cleanup SQL is
//! generated as text for the user to review; it is never executed here.

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Progress {
    pub phase: String,
    pub current: usize,
    pub total: usize,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IntegrityMode {
    Off,
    Quick,
    Full,
}

impl IntegrityMode {
    pub fn from_str(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "off" | "none" => IntegrityMode::Off,
            "full" => IntegrityMode::Full,
            _ => IntegrityMode::Quick,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            IntegrityMode::Off => "off",
            IntegrityMode::Quick => "quick",
            IntegrityMode::Full => "full",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub paths: Vec<String>,
    pub recursive: bool,
    pub count_rows: bool,
    pub date_range: bool,
    pub max_files: usize,
    /// 0 = auto (CPU count, capped at 8). Analysis runs in parallel workers.
    pub workers: usize,
    /// Reuse per-database results from the app's own cache file when the
    /// database file (size + mtime + WAL size) is unchanged.
    pub use_cache: bool,
    /// Cache file location. None = default under the user cache directory.
    pub cache_path: Option<String>,
    /// Hash files that share the same size to find exact duplicates.
    pub hash_duplicates: bool,
    pub integrity: IntegrityMode,
    pub index_analysis: bool,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            paths: vec![],
            recursive: true,
            count_rows: true,
            date_range: true,
            max_files: 5000,
            workers: 0,
            use_cache: true,
            cache_path: None,
            hash_duplicates: true,
            integrity: IntegrityMode::Quick,
            index_analysis: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ColumnInfo {
    pub name: String,
    pub decl_type: String,
    pub not_null: bool,
    pub pk: i64,
    pub dflt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IndexInfo {
    pub name: String,
    pub table: String,
    pub columns: Vec<String>,
    pub unique: bool,
    pub origin: String,
    pub partial: bool,
    pub bytes: Option<i64>,
    pub sql: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TableInfo {
    pub name: String,
    pub kind: String,
    pub rows: Option<i64>,
    pub bytes: Option<i64>,
    pub columns: Vec<String>,
    pub columns_detail: Vec<ColumnInfo>,
    pub indexes: Vec<String>,
    pub create_sql: String,
    pub date_col: String,
    pub date_min: String,
    pub date_max: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DbInfo {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub wal_bytes: u64,
    pub modified_unix: i64,
    pub modified_nanos: u32,
    pub page_size: i64,
    pub page_count: i64,
    pub freelist_pages: i64,
    pub journal_mode: String,
    pub user_version: i64,
    pub encoding: String,
    /// SHA-256 of the whole schema (sqlite_master SQL). Same hash = same schema.
    pub schema_hash: String,
    /// File content hash, filled only for same-size duplicate checks.
    pub sha256: String,
    /// "full" | "sampled" | "" (not hashed)
    pub hash_kind: String,
    /// "ok" | "skipped" | problem summary
    pub integrity: String,
    pub integrity_messages: Vec<String>,
    pub fk_violations: Option<i64>,
    pub from_cache: bool,
    pub tables: Vec<TableInfo>,
    pub indexes: Vec<IndexInfo>,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Candidate {
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub est_saving_bytes: i64,
    pub confidence: String, // high | medium | low
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DuplicateGroup {
    pub hash: String,
    pub hash_kind: String, // full | sampled
    pub bytes_each: u64,
    pub wasted_bytes: u64,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SchemaVariant {
    pub signature: String,
    pub columns_desc: String,
    pub dbs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SchemaComparison {
    pub table: String,
    pub identical: bool,
    pub variants: Vec<SchemaVariant>,
    pub differences: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IndexFinding {
    pub kind: String, // duplicate-index | redundant-prefix | large-index | many-indexes
    pub db_path: String,
    pub table: String,
    pub index: String,
    pub detail: String,
    pub bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SnapshotTable {
    pub name: String,
    pub rows: Option<i64>,
    pub bytes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SnapshotDb {
    pub path: String,
    pub bytes: u64,
    pub wal_bytes: u64,
    pub schema_hash: String,
    pub sha256: String,
    pub tables: Vec<SnapshotTable>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Snapshot {
    pub version: u32,
    pub generated_unix: i64,
    pub dbs: Vec<SnapshotDb>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChangedDb {
    pub path: String,
    pub bytes_delta: i64,
    pub schema_changed: bool,
    pub tables_added: Vec<String>,
    pub tables_removed: Vec<String>,
    pub row_changes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SnapshotDiff {
    pub old_generated_unix: i64,
    pub new_generated_unix: i64,
    pub added_dbs: Vec<String>,
    pub removed_dbs: Vec<String>,
    pub changed_dbs: Vec<ChangedDb>,
    pub unchanged_dbs: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Report {
    pub generated_unix: i64,
    pub dbs: Vec<DbInfo>,
    pub candidates: Vec<Candidate>,
    pub duplicate_groups: Vec<DuplicateGroup>,
    pub schema_comparisons: Vec<SchemaComparison>,
    pub index_findings: Vec<IndexFinding>,
    /// Cleanup SQL text for manual review. Generated only, never executed.
    pub cleanup_sql: String,
    pub snapshot: Snapshot,
    pub total_bytes: u64,
    pub total_tables: usize,
    pub scanned_files: usize,
    pub truncated: bool,
    pub workers_used: usize,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub elapsed_ms: u64,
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

/// Default cache location: $XDG_CACHE_HOME/omadbclean/scan-cache.json or
/// ~/.cache/omadbclean/scan-cache.json. The app's own file, never next to a DB.
pub fn default_cache_path() -> Option<PathBuf> {
    if let Ok(x) = std::env::var("XDG_CACHE_HOME") {
        if !x.trim().is_empty() {
            return Some(PathBuf::from(x).join("omadbclean").join("scan-cache.json"));
        }
    }
    std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".cache").join("omadbclean").join("scan-cache.json"))
}

fn resolve_cache_path(opts: &ScanOptions) -> Option<PathBuf> {
    match &opts.cache_path {
        Some(p) if !p.trim().is_empty() => Some(expand_home(p)),
        _ => default_cache_path(),
    }
}

/// Deletes only this app's own scan-cache file. Never touches any database.
pub fn clear_cache(cache_path: Option<&str>) -> Result<String, String> {
    let path = match cache_path {
        Some(p) if !p.trim().is_empty() => expand_home(p),
        _ => default_cache_path().ok_or_else(|| "no cache directory".to_string())?,
    };
    match fs::remove_file(&path) {
        Ok(()) => Ok(format!("cache cleared: {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok(format!("cache already empty: {}", path.display()))
        }
        Err(e) => Err(e.to_string()),
    }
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

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Content hash for duplicate detection. Files up to 256 MiB are hashed in
/// full; larger files use sampled 1 MiB blocks (start / quarters / end) plus
/// the file size, and are honestly labelled "sampled".
fn hash_file(path: &Path, bytes: u64, cancel: &AtomicBool) -> Option<(String, &'static str)> {
    const FULL_LIMIT: u64 = 256 * 1024 * 1024;
    const BLOCK: u64 = 1024 * 1024;
    let mut f = fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    if bytes <= FULL_LIMIT {
        let mut buf = vec![0u8; BLOCK as usize];
        loop {
            if cancel.load(Ordering::Relaxed) { return None; }
            let n = f.read(&mut buf).ok()?;
            if n == 0 { break; }
            hasher.update(&buf[..n]);
        }
        Some((hex(&hasher.finalize()), "full"))
    } else {
        hasher.update(bytes.to_le_bytes());
        let offsets = [0u64, bytes / 4, bytes / 2, bytes * 3 / 4, bytes.saturating_sub(BLOCK)];
        let mut buf = vec![0u8; BLOCK as usize];
        for off in offsets {
            if cancel.load(Ordering::Relaxed) { return None; }
            f.seek(SeekFrom::Start(off)).ok()?;
            let mut filled = 0usize;
            while filled < buf.len() {
                let n = f.read(&mut buf[filled..]).ok()?;
                if n == 0 { break; }
                filled += n;
            }
            hasher.update(off.to_le_bytes());
            hasher.update(&buf[..filled]);
        }
        Some((hex(&hasher.finalize()), "sampled"))
    }
}

fn file_stamp(path: &Path) -> (u64, i64, u32, u64) {
    let (mut bytes, mut secs, mut nanos) = (0u64, 0i64, 0u32);
    if let Ok(md) = fs::metadata(path) {
        bytes = md.len();
        if let Ok(t) = md.modified() {
            if let Ok(d) = t.duration_since(UNIX_EPOCH) {
                secs = d.as_secs() as i64;
                nanos = d.subsec_nanos();
            }
        }
    }
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    let wal_bytes = fs::metadata(&wal).map(|m| m.len()).unwrap_or(0);
    (bytes, secs, nanos, wal_bytes)
}

fn analyze(path: &Path, opts: &ScanOptions, cancel: &AtomicBool) -> DbInfo {
    let mut info = DbInfo {
        path: path.display().to_string(),
        name: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        integrity: "skipped".into(),
        ..Default::default()
    };
    let (bytes, secs, nanos, wal_bytes) = file_stamp(path);
    info.bytes = bytes;
    info.modified_unix = secs;
    info.modified_nanos = nanos;
    info.wal_bytes = wal_bytes;

    let conn = match Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) {
        Ok(c) => c,
        Err(e) => { info.error = format!("open failed: {}", e); return info; }
    };
    let _ = conn.execute_batch("PRAGMA query_only=ON; PRAGMA busy_timeout=3000;");
    info.page_size = pragma_i64(&conn, "page_size");
    info.page_count = pragma_i64(&conn, "page_count");
    info.freelist_pages = pragma_i64(&conn, "freelist_count");
    info.user_version = pragma_i64(&conn, "user_version");
    info.journal_mode = conn.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0)).unwrap_or_default();
    info.encoding = conn.query_row("PRAGMA encoding", [], |r| r.get::<_, String>(0)).unwrap_or_default();

    // Per-object bytes via dbstat when compiled in.
    let mut sizes: BTreeMap<String, i64> = BTreeMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT name, SUM(pgsize) FROM dbstat GROUP BY name") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
            for row in rows.flatten() { sizes.insert(row.0, row.1); }
        }
    }

    let mut objects: Vec<(String, String, String)> = Vec::new(); // type, name, sql
    match conn.prepare("SELECT type, name, COALESCE(sql,'') FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY type, name") {
        Ok(mut stmt) => {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))) {
                for row in rows.flatten() { objects.push(row); }
            }
        }
        Err(e) => { info.error = format!("schema read failed: {}", e); return info; }
    }

    // Whole-schema hash: identical hash = identical schema text.
    {
        let mut hasher = Sha256::new();
        for (kind, name, sql) in &objects {
            hasher.update(kind.as_bytes());
            hasher.update(b"\0");
            hasher.update(name.as_bytes());
            hasher.update(b"\0");
            hasher.update(sql.trim().as_bytes());
            hasher.update(b"\n");
        }
        info.schema_hash = hex(&hasher.finalize());
    }

    let sql_by_name: BTreeMap<String, String> = objects.iter()
        .map(|(_, n, s)| (n.clone(), s.clone())).collect();

    let mut index_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT tbl_name, name FROM sqlite_master WHERE type='index' AND name NOT LIKE 'sqlite_%'") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
            for row in rows.flatten() { index_map.entry(row.0).or_default().push(row.1); }
        }
    }

    for (kind, name, sql) in &objects {
        if cancel.load(Ordering::Relaxed) { break; }
        if kind != "table" && kind != "view" { continue; }
        let mut t = TableInfo {
            name: name.clone(),
            kind: kind.clone(),
            create_sql: sql.clone(),
            ..Default::default()
        };
        t.bytes = sizes.get(name).copied();
        t.indexes = index_map.get(name).cloned().unwrap_or_default();
        if let Ok(mut stmt) = conn.prepare(&format!("PRAGMA table_info({})", quote_ident(name))) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok(ColumnInfo {
                    name: r.get::<_, String>(1)?,
                    decl_type: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    not_null: r.get::<_, i64>(3)? != 0,
                    dflt: r.get::<_, Option<rusqlite::types::Value>>(4)?
                        .map(|v| fmt_value(&v)).unwrap_or_default(),
                    pk: r.get::<_, i64>(5)?,
                })
            }) {
                for c in rows.flatten() {
                    t.columns.push(c.name.clone());
                    t.columns_detail.push(c);
                }
            }
        }
        if opts.count_rows && kind == "table" {
            t.rows = conn.query_row(&format!("SELECT COUNT(*) FROM {}", quote_ident(name)), [], |r| r.get::<_, i64>(0)).ok();
        }
        if opts.date_range && kind == "table" {
            let date_col = t.columns.iter().find(|c| {
                let l = c.to_ascii_lowercase();
                l.contains("date") || l.contains("time") || l.contains("created") || l.contains("updated")
                    || l.ends_with("_at") || l.ends_with("_dt") || l == "day" || l == "ymd"
            }).cloned();
            if let Some(col) = date_col {
                let q = format!("SELECT MIN({0}), MAX({0}) FROM {1}", quote_ident(&col), quote_ident(name));
                if let Ok((mn, mx)) = conn.query_row(&q, [], |r| {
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

    if opts.index_analysis {
        for t in info.tables.iter().filter(|t| t.kind == "table") {
            if cancel.load(Ordering::Relaxed) { break; }
            let list_sql = format!("PRAGMA index_list({})", quote_ident(&t.name));
            let mut idx_rows: Vec<(String, bool, String, bool)> = Vec::new();
            if let Ok(mut stmt) = conn.prepare(&list_sql) {
                // seq, name, unique, origin, partial (older SQLite may lack partial)
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)? != 0,
                        r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                        r.get::<_, Option<i64>>(4)?.unwrap_or(0) != 0,
                    ))
                }) {
                    for row in rows.flatten() { idx_rows.push(row); }
                }
            }
            for (iname, unique, origin, partial) in idx_rows {
                let mut cols: Vec<String> = Vec::new();
                let x_sql = format!("PRAGMA index_xinfo({})", quote_ident(&iname));
                if let Ok(mut stmt) = conn.prepare(&x_sql) {
                    if let Ok(rows) = stmt.query_map([], |r| {
                        Ok((
                            r.get::<_, i64>(1)?, // cid: -2 expression, -1 rowid
                            r.get::<_, Option<String>>(2)?,
                            r.get::<_, i64>(5)?, // key
                        ))
                    }) {
                        for (cid, cname, key) in rows.flatten() {
                            if key == 0 { continue; }
                            cols.push(match (cid, cname) {
                                (-2, _) => "(expression)".to_string(),
                                (-1, _) => "rowid".to_string(),
                                (_, Some(n)) => n,
                                _ => "?".to_string(),
                            });
                        }
                    }
                }
                info.indexes.push(IndexInfo {
                    name: iname.clone(),
                    table: t.name.clone(),
                    columns: cols,
                    unique,
                    origin,
                    partial,
                    bytes: sizes.get(&iname).copied(),
                    sql: sql_by_name.get(&iname).cloned().unwrap_or_default(),
                });
            }
        }
        info.indexes.sort_by(|a, b| b.bytes.unwrap_or(0).cmp(&a.bytes.unwrap_or(0)));
    }

    // Integrity check (read-only). quick_check skips some index/content
    // cross-checks; full integrity_check also counts foreign-key violations.
    match opts.integrity {
        IntegrityMode::Off => { info.integrity = "skipped".into(); }
        mode => {
            let pragma = if mode == IntegrityMode::Full { "integrity_check" } else { "quick_check" };
            let mut messages: Vec<String> = Vec::new();
            match conn.prepare(&format!("PRAGMA {}(20)", pragma)) {
                Ok(mut stmt) => match stmt.query_map([], |r| r.get::<_, String>(0)) {
                    Ok(rows) => { for m in rows.flatten() { messages.push(m); } }
                    Err(e) => messages.push(format!("{} failed: {}", pragma, e)),
                },
                Err(e) => messages.push(format!("{} failed: {}", pragma, e)),
            }
            if messages.len() == 1 && messages[0] == "ok" {
                info.integrity = "ok".into();
                info.integrity_messages = vec![];
            } else if messages.is_empty() {
                info.integrity = "unknown".into();
            } else {
                info.integrity = format!("{} problem(s)", messages.len());
                info.integrity_messages = messages;
            }
            if mode == IntegrityMode::Full {
                info.fk_violations = conn
                    .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| r.get::<_, i64>(0))
                    .ok();
            }
        }
    }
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

// ---------- scan cache (app's own file only) ----------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CacheEntry {
    bytes: u64,
    modified_unix: i64,
    modified_nanos: u32,
    wal_bytes: u64,
    options_key: String,
    cached_unix: i64,
    db: DbInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CacheFile {
    version: u32,
    entries: BTreeMap<String, CacheEntry>,
}

fn options_key(opts: &ScanOptions) -> String {
    format!(
        "rows={} dates={} integrity={} index={}",
        opts.count_rows, opts.date_range, opts.integrity.as_str(), opts.index_analysis
    )
}

fn load_cache(path: &Path, warnings: &mut Vec<String>) -> CacheFile {
    match fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<CacheFile>(&text) {
            Ok(c) if c.version == 1 => c,
            Ok(_) => CacheFile { version: 1, entries: BTreeMap::new() },
            Err(e) => {
                warnings.push(format!("cache ignored (unreadable): {}", e));
                CacheFile { version: 1, entries: BTreeMap::new() }
            }
        },
        Err(_) => CacheFile { version: 1, entries: BTreeMap::new() },
    }
}

fn save_cache(path: &Path, cache: &mut CacheFile, warnings: &mut Vec<String>) {
    // Keep the cache bounded: newest 2000 entries.
    if cache.entries.len() > 2000 {
        let mut by_age: Vec<(i64, String)> = cache.entries.iter()
            .map(|(k, v)| (v.cached_unix, k.clone())).collect();
        by_age.sort();
        let drop_n = cache.entries.len() - 2000;
        for (_, k) in by_age.into_iter().take(drop_n) { cache.entries.remove(&k); }
    }
    if let Some(parent) = path.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            warnings.push(format!("cache not saved: {}", e));
            return;
        }
    }
    match serde_json::to_string(cache) {
        Ok(text) => {
            let tmp = PathBuf::from(format!("{}.tmp", path.display()));
            if fs::write(&tmp, text).is_ok() {
                if let Err(e) = fs::rename(&tmp, path) {
                    warnings.push(format!("cache not saved: {}", e));
                }
            } else {
                warnings.push("cache not saved: write failed".into());
            }
        }
        Err(e) => warnings.push(format!("cache not saved: {}", e)),
    }
}

// ---------- duplicate files (content hash) ----------

fn build_duplicate_groups(dbs: &[DbInfo]) -> Vec<DuplicateGroup> {
    let mut by_hash: BTreeMap<String, Vec<&DbInfo>> = BTreeMap::new();
    for db in dbs {
        if !db.sha256.is_empty() {
            by_hash.entry(db.sha256.clone()).or_default().push(db);
        }
    }
    let mut out: Vec<DuplicateGroup> = Vec::new();
    for (hash, hits) in by_hash {
        if hits.len() < 2 { continue; }
        let bytes_each = hits[0].bytes;
        out.push(DuplicateGroup {
            hash,
            hash_kind: hits[0].hash_kind.clone(),
            bytes_each,
            wasted_bytes: bytes_each.saturating_mul((hits.len() - 1) as u64),
            paths: hits.iter().map(|d| d.path.clone()).collect(),
        });
    }
    out.sort_by(|a, b| b.wasted_bytes.cmp(&a.wasted_bytes));
    out
}

// ---------- schema comparison (same table across databases) ----------

fn column_signature(t: &TableInfo) -> String {
    t.columns_detail.iter()
        .map(|c| format!("{}:{}:{}:{}", c.name.to_ascii_lowercase(), c.decl_type.to_ascii_uppercase(), c.not_null as u8, c.pk))
        .collect::<Vec<_>>()
        .join("|")
}

fn columns_desc(t: &TableInfo) -> String {
    t.columns_detail.iter()
        .map(|c| {
            let mut s = c.name.clone();
            if !c.decl_type.is_empty() { s.push(' '); s.push_str(&c.decl_type); }
            if c.pk > 0 { s.push_str(" PK"); }
            if c.not_null { s.push_str(" NOT NULL"); }
            s
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn build_schema_comparisons(dbs: &[DbInfo]) -> Vec<SchemaComparison> {
    let mut by_table: BTreeMap<String, Vec<(&DbInfo, &TableInfo)>> = BTreeMap::new();
    for db in dbs {
        for t in &db.tables {
            if t.kind == "table" {
                by_table.entry(t.name.to_ascii_lowercase()).or_default().push((db, t));
            }
        }
    }
    let mut out: Vec<SchemaComparison> = Vec::new();
    for (name, hits) in &by_table {
        let distinct: BTreeSet<&str> = hits.iter().map(|(d, _)| d.path.as_str()).collect();
        if distinct.len() < 2 { continue; }

        let mut variants_map: BTreeMap<String, SchemaVariant> = BTreeMap::new();
        for (db, t) in hits {
            let sig = column_signature(t);
            let v = variants_map.entry(sig.clone()).or_insert_with(|| SchemaVariant {
                signature: sig,
                columns_desc: columns_desc(t),
                dbs: vec![],
            });
            v.dbs.push(db.path.clone());
        }
        let variants: Vec<SchemaVariant> = variants_map.into_values().collect();

        // Index-set differences also count as schema differences.
        let index_sets: BTreeSet<String> = hits.iter()
            .map(|(_, t)| {
                let mut ix: Vec<String> = t.indexes.iter().map(|i| i.to_ascii_lowercase()).collect();
                ix.sort();
                ix.join(",")
            })
            .collect();

        let mut differences: Vec<String> = Vec::new();
        if variants.len() > 1 {
            // Columns present in some variants but not others.
            let mut col_dbs: BTreeMap<String, usize> = BTreeMap::new();
            for (_, t) in hits {
                for c in &t.columns { *col_dbs.entry(c.to_ascii_lowercase()).or_default() += 1; }
            }
            for (col, n) in &col_dbs {
                if *n < hits.len() {
                    differences.push(format!("column '{}' exists in {} of {} databases", col, n, hits.len()));
                }
            }
            // Same column, different declared type.
            let mut col_types: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for (_, t) in hits {
                for c in &t.columns_detail {
                    col_types.entry(c.name.to_ascii_lowercase()).or_default()
                        .insert(c.decl_type.to_ascii_uppercase());
                }
            }
            for (col, types) in &col_types {
                if types.len() > 1 {
                    differences.push(format!("column '{}' type differs: {}", col,
                        types.iter().cloned().collect::<Vec<_>>().join(" / ")));
                }
            }
            if differences.is_empty() {
                differences.push("column order, NOT NULL, or primary key differs".into());
            }
        }
        if index_sets.len() > 1 {
            differences.push("index sets differ between databases".into());
        }

        out.push(SchemaComparison {
            table: name.clone(),
            identical: variants.len() == 1 && index_sets.len() <= 1,
            variants,
            differences,
        });
    }
    // Differences first, then by name.
    out.sort_by(|a, b| a.identical.cmp(&b.identical).then(a.table.cmp(&b.table)));
    out
}

// ---------- index analysis ----------

fn build_index_findings(dbs: &[DbInfo]) -> Vec<IndexFinding> {
    let mut out: Vec<IndexFinding> = Vec::new();
    for db in dbs {
        let table_bytes: BTreeMap<&str, i64> = db.tables.iter()
            .map(|t| (t.name.as_str(), t.bytes.unwrap_or(0))).collect();
        let mut by_table: BTreeMap<&str, Vec<&IndexInfo>> = BTreeMap::new();
        for ix in &db.indexes {
            by_table.entry(ix.table.as_str()).or_default().push(ix);
        }
        for (table, ixs) in &by_table {
            // Deterministic order so the keeper of a duplicate pair is stable.
            let mut ixs: Vec<&IndexInfo> = ixs.clone();
            ixs.sort_by(|a, b| a.name.cmp(&b.name));
            // Exact duplicates: same columns + unique + partial.
            let mut seen: BTreeMap<String, &IndexInfo> = BTreeMap::new();
            let mut dup_involved: BTreeSet<String> = BTreeSet::new();
            for ix in ixs.iter() {
                if ix.origin != "c" { continue; } // only CREATE INDEX ones are droppable
                let key = format!("{}|{}|{}", ix.columns.join(",").to_ascii_lowercase(), ix.unique, ix.partial);
                if let Some(first) = seen.get(&key) {
                    dup_involved.insert(first.name.clone());
                    dup_involved.insert(ix.name.clone());
                    out.push(IndexFinding {
                        kind: "duplicate-index".into(),
                        db_path: db.path.clone(),
                        table: table.to_string(),
                        index: ix.name.clone(),
                        detail: format!("Same columns ({}) as index '{}'. One of them can be dropped.",
                            ix.columns.join(", "), first.name),
                        bytes: ix.bytes.unwrap_or(0),
                    });
                } else {
                    seen.insert(key, ix);
                }
            }
            // Redundant prefix: non-unique, non-partial index whose columns are
            // a strict prefix of another index on the same table.
            for a in ixs.iter() {
                if a.origin != "c" || a.unique || a.partial || a.columns.is_empty() { continue; }
                // Already part of a duplicate pair: one suggestion is enough,
                // otherwise both copies would be proposed for dropping.
                if dup_involved.contains(&a.name) { continue; }
                for b in ixs.iter() {
                    if b.name == a.name || b.partial { continue; }
                    if b.columns.len() > a.columns.len()
                        && b.columns[..a.columns.len()].iter().map(|c| c.to_ascii_lowercase())
                            .eq(a.columns.iter().map(|c| c.to_ascii_lowercase()))
                    {
                        out.push(IndexFinding {
                            kind: "redundant-prefix".into(),
                            db_path: db.path.clone(),
                            table: table.to_string(),
                            index: a.name.clone(),
                            detail: format!("Columns ({}) are a prefix of index '{}' ({}). Queries can use the longer index.",
                                a.columns.join(", "), b.name, b.columns.join(", ")),
                            bytes: a.bytes.unwrap_or(0),
                        });
                        break;
                    }
                }
            }
            if ixs.len() >= 8 {
                out.push(IndexFinding {
                    kind: "many-indexes".into(),
                    db_path: db.path.clone(),
                    table: table.to_string(),
                    index: String::new(),
                    detail: format!("Table has {} indexes ({} bytes total). Each one slows down writes.",
                        ixs.len(), ixs.iter().map(|i| i.bytes.unwrap_or(0)).sum::<i64>()),
                    bytes: ixs.iter().map(|i| i.bytes.unwrap_or(0)).sum(),
                });
            }
        }
        for ix in &db.indexes {
            let b = ix.bytes.unwrap_or(0);
            let tb = table_bytes.get(ix.table.as_str()).copied().unwrap_or(0);
            if b > 100 * 1024 * 1024 && tb > 0 && b > tb {
                out.push(IndexFinding {
                    kind: "large-index".into(),
                    db_path: db.path.clone(),
                    table: ix.table.clone(),
                    index: ix.name.clone(),
                    detail: format!("Index is larger than its table ({} vs {} bytes). Check wide/JSON columns.",
                        b, tb),
                    bytes: b,
                });
            }
        }
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out
}

// ---------- cleanup candidates ----------

fn build_candidates(dbs: &[DbInfo], duplicate_groups: &[DuplicateGroup], index_findings: &[IndexFinding]) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();

    // 0) Exact duplicate files (content hash).
    for g in duplicate_groups {
        out.push(Candidate {
            kind: "duplicate-file".into(),
            title: format!("identical database file x{} ({} hash)", g.paths.len(), g.hash_kind),
            detail: if g.hash_kind == "full" {
                "SHA-256 of the whole file matches. Keeping one copy is enough; confirm which path the program opens.".into()
            } else {
                "Sampled hash (start/quarter/middle/end blocks + size) matches. Very likely identical; verify before removing a copy.".into()
            },
            est_saving_bytes: g.wasted_bytes as i64,
            confidence: if g.hash_kind == "full" { "high".into() } else { "medium".into() },
            items: g.paths.clone(),
        });
    }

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
        let sigs: BTreeSet<String> = hits.iter().map(|(_, t)| column_signature(t)).collect();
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
            detail: format!("same schema: {}, rows close: {}. If one copy is kept, the rest is a cleanup candidate (upper-bound estimate).",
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
        if db.integrity != "ok" && db.integrity != "skipped" && db.error.is_empty() {
            out.push(Candidate {
                kind: "integrity".into(),
                title: format!("{}: integrity check {}", db.name, db.integrity),
                detail: db.integrity_messages.iter().take(3).cloned().collect::<Vec<_>>().join(" / "),
                est_saving_bytes: 0,
                confidence: "high".into(),
                items: vec![db.path.clone()],
            });
        }
        if let Some(fk) = db.fk_violations {
            if fk > 0 {
                out.push(Candidate {
                    kind: "integrity".into(),
                    title: format!("{}: {} foreign-key violation(s)", db.name, fk),
                    detail: "Rows reference missing parent rows. Review before any cleanup.".into(),
                    est_saving_bytes: 0,
                    confidence: "high".into(),
                    items: vec![db.path.clone()],
                });
            }
        }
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

    // 4) Duplicate / redundant indexes.
    for f in index_findings {
        if f.kind == "duplicate-index" || f.kind == "redundant-prefix" {
            out.push(Candidate {
                kind: f.kind.clone(),
                title: format!("index '{}' on {}", f.index, f.table),
                detail: f.detail.clone(),
                est_saving_bytes: f.bytes,
                confidence: if f.kind == "duplicate-index" { "high".into() } else { "medium".into() },
                items: vec![format!("{} :: {}", f.db_path, f.index)],
            });
        }
    }

    // 5) Known unused / collect-only / archive / retention tables (source audit 2026-12-23).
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

// ---------- snapshot + diff ----------

pub fn snapshot_from_dbs(dbs: &[DbInfo]) -> Snapshot {
    Snapshot {
        version: 1,
        generated_unix: now_unix(),
        dbs: dbs.iter().map(|db| SnapshotDb {
            path: db.path.clone(),
            bytes: db.bytes,
            wal_bytes: db.wal_bytes,
            schema_hash: db.schema_hash.clone(),
            sha256: db.sha256.clone(),
            tables: db.tables.iter().map(|t| SnapshotTable {
                name: t.name.clone(),
                rows: t.rows,
                bytes: t.bytes,
            }).collect(),
        }).collect(),
    }
}

pub fn diff_snapshots(old: &Snapshot, new: &Snapshot) -> SnapshotDiff {
    let old_map: BTreeMap<&str, &SnapshotDb> = old.dbs.iter().map(|d| (d.path.as_str(), d)).collect();
    let new_map: BTreeMap<&str, &SnapshotDb> = new.dbs.iter().map(|d| (d.path.as_str(), d)).collect();
    let mut diff = SnapshotDiff {
        old_generated_unix: old.generated_unix,
        new_generated_unix: new.generated_unix,
        ..Default::default()
    };
    for path in new_map.keys() {
        if !old_map.contains_key(path) { diff.added_dbs.push(path.to_string()); }
    }
    for path in old_map.keys() {
        if !new_map.contains_key(path) { diff.removed_dbs.push(path.to_string()); }
    }
    for (path, nd) in &new_map {
        let Some(od) = old_map.get(path) else { continue };
        let old_tables: BTreeMap<&str, &SnapshotTable> = od.tables.iter().map(|t| (t.name.as_str(), t)).collect();
        let new_tables: BTreeMap<&str, &SnapshotTable> = nd.tables.iter().map(|t| (t.name.as_str(), t)).collect();
        let tables_added: Vec<String> = new_tables.keys()
            .filter(|k| !old_tables.contains_key(*k)).map(|k| k.to_string()).collect();
        let tables_removed: Vec<String> = old_tables.keys()
            .filter(|k| !new_tables.contains_key(*k)).map(|k| k.to_string()).collect();
        let mut row_changes: Vec<String> = Vec::new();
        for (name, nt) in &new_tables {
            if let Some(ot) = old_tables.get(name) {
                if ot.rows != nt.rows {
                    row_changes.push(format!("{}: rows {} -> {}",
                        name,
                        ot.rows.map(|r| r.to_string()).unwrap_or_else(|| "?".into()),
                        nt.rows.map(|r| r.to_string()).unwrap_or_else(|| "?".into())));
                }
            }
        }
        let bytes_delta = nd.bytes as i64 - od.bytes as i64;
        let schema_changed = od.schema_hash != nd.schema_hash;
        if bytes_delta == 0 && !schema_changed && tables_added.is_empty()
            && tables_removed.is_empty() && row_changes.is_empty() {
            diff.unchanged_dbs += 1;
        } else {
            diff.changed_dbs.push(ChangedDb {
                path: path.to_string(),
                bytes_delta,
                schema_changed,
                tables_added,
                tables_removed,
                row_changes,
            });
        }
    }
    diff
}

/// Parses a saved snapshot JSON and diffs it against the current snapshot.
pub fn diff_snapshot_json(old_json: &str, new: &Snapshot) -> Result<SnapshotDiff, String> {
    let old: Snapshot = serde_json::from_str(old_json)
        .map_err(|e| format!("snapshot file is not a valid OMA-DBClean snapshot: {}", e))?;
    Ok(diff_snapshots(&old, new))
}

// ---------- cleanup SQL (generated text only, never executed) ----------

/// Builds a review-only cleanup SQL script. Every executable statement is
/// commented out; the user reviews, backs up, uncomments, and runs it by
/// hand in sqlite3. This program never executes any of it.
pub fn generate_cleanup_sql(dbs: &[DbInfo], candidates: &[Candidate], index_findings: &[IndexFinding]) -> String {
    let mut s = String::new();
    s.push_str("-- OMA-DBClean cleanup SQL (generated only - this program never executes it)\n");
    s.push_str("-- Review each block, back up the database first, stop the owning program,\n");
    s.push_str("-- then uncomment only the statements you approve and run them yourself:\n");
    s.push_str("--   sqlite3 \"<db path>\" < this-file.sql\n");
    s.push_str("-- Every statement below is commented out on purpose.\n\n");

    let mut any = false;

    // Duplicate / redundant indexes.
    let idx: Vec<&IndexFinding> = index_findings.iter()
        .filter(|f| (f.kind == "duplicate-index" || f.kind == "redundant-prefix") && !f.index.is_empty())
        .collect();
    if !idx.is_empty() {
        any = true;
        s.push_str("-- ===== duplicate / redundant indexes =====\n");
        let mut current_db = String::new();
        for f in idx {
            if f.db_path != current_db {
                current_db = f.db_path.clone();
                s.push_str(&format!("\n-- database: {}\n", f.db_path));
            }
            s.push_str(&format!("-- {} on {} ({} bytes): {}\n", f.kind, f.table, f.bytes, f.detail));
            s.push_str(&format!("-- DROP INDEX IF EXISTS {};\n", quote_ident(&f.index)));
        }
        s.push('\n');
    }

    // Known unused / collect-only / archive tables, and retention templates.
    for db in dbs {
        let mut lines: Vec<String> = Vec::new();
        for t in &db.tables {
            if t.kind != "table" { continue; }
            let lname = t.name.to_ascii_lowercase();
            if let Some((_, kind, _, reason)) = KNOWN_TABLES.iter().find(|(n, _, _, _)| *n == lname) {
                match *kind {
                    "unused-table" | "collect-only" | "archive-table" => {
                        lines.push(format!("-- {} {} (rows {}, bytes {}): {}",
                            kind, t.name,
                            t.rows.map(|r| r.to_string()).unwrap_or_else(|| "?".into()),
                            t.bytes.map(|b| b.to_string()).unwrap_or_else(|| "?".into()),
                            reason));
                        lines.push(format!("-- DROP TABLE IF EXISTS {};", quote_ident(&t.name)));
                    }
                    "retention-table" => {
                        lines.push(format!("-- retention {}: {}", t.name, reason));
                        if !t.date_col.is_empty() {
                            lines.push(format!("-- DELETE FROM {} WHERE {} < 'YYYY-MM-DD'; -- set the retention date yourself",
                                quote_ident(&t.name), quote_ident(&t.date_col)));
                        } else {
                            lines.push(format!("-- DELETE FROM {} WHERE <condition>; -- no date column detected, write the condition yourself",
                                quote_ident(&t.name)));
                        }
                    }
                    _ => {}
                }
            }
        }
        // Free pages / WAL.
        let reclaim = db.freelist_pages.saturating_mul(db.page_size);
        if reclaim > 10 * 1024 * 1024 {
            lines.push(format!("-- free pages: {} pages, about {} bytes reclaimable", db.freelist_pages, reclaim));
            lines.push("-- VACUUM; -- rewrites the whole file; needs free disk space about the DB size".into());
        }
        if db.wal_bytes > 100 * 1024 * 1024 {
            lines.push(format!("-- large WAL: {} bytes", db.wal_bytes));
            lines.push("-- PRAGMA wal_checkpoint(TRUNCATE); -- better done by the owning program".into());
        }
        if !lines.is_empty() {
            any = true;
            s.push_str(&format!("-- ===== {} =====\n", db.path));
            for l in lines { s.push_str(&l); s.push('\n'); }
            s.push('\n');
        }
    }

    // Things SQL cannot decide: listed as comments only, no commands.
    let notes: Vec<&Candidate> = candidates.iter()
        .filter(|c| matches!(c.kind.as_str(), "duplicate-file" | "table-overlap" | "same-name" | "backup-like"))
        .take(30)
        .collect();
    if !notes.is_empty() {
        any = true;
        s.push_str("-- ===== decide by hand (no SQL generated for these) =====\n");
        for c in notes {
            s.push_str(&format!("-- [{}] {} (est. saving up to {} bytes, confidence {})\n",
                c.kind, c.title, c.est_saving_bytes, c.confidence));
            for item in &c.items {
                s.push_str(&format!("--   {}\n", item));
            }
        }
        s.push('\n');
    }

    if !any {
        s.push_str("-- No cleanup candidates found in this scan.\n");
    }
    s
}

// ---------- scan (parallel + cache + hash) ----------

pub fn scan<F>(opts: &ScanOptions, cancel: &AtomicBool, progress: F) -> Report
where
    F: Fn(Progress) + Sync,
{
    let started = Instant::now();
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
    let auto_workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).min(8);
    let workers = if opts.workers == 0 { auto_workers } else { opts.workers.min(16) }
        .max(1).min(total.max(1));

    // Cache (app's own file). Entries are reused only when the database file
    // stamp (size + mtime + WAL size) and the analysis options all match.
    let cache_path = if opts.use_cache { resolve_cache_path(opts) } else { None };
    let mut cache = match &cache_path {
        Some(p) => load_cache(p, &mut warnings),
        None => CacheFile { version: 1, entries: BTreeMap::new() },
    };
    let opt_key = options_key(opts);
    let cache_snapshot: BTreeMap<String, CacheEntry> = cache.entries.clone();

    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let results: Mutex<Vec<DbInfo>> = Mutex::new(Vec::new());
    let hits = AtomicUsize::new(0);

    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                if cancel.load(Ordering::Relaxed) { return; }
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= total { return; }
                let path = &files[i];
                let (bytes, secs, nanos, wal_bytes) = file_stamp(path);
                let key = path.display().to_string();
                let mut info: Option<DbInfo> = None;
                if opts.use_cache {
                    if let Some(entry) = cache_snapshot.get(&key) {
                        if entry.bytes == bytes && entry.modified_unix == secs
                            && entry.modified_nanos == nanos && entry.wal_bytes == wal_bytes
                            && entry.options_key == opt_key && entry.db.error.is_empty()
                        {
                            let mut db = entry.db.clone();
                            db.from_cache = true;
                            info = Some(db);
                            hits.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
                let info = info.unwrap_or_else(|| analyze(path, opts, cancel));
                let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                progress(Progress {
                    phase: "analyze".into(),
                    current: d,
                    total,
                    message: path.display().to_string(),
                });
                results.lock().unwrap().push(info);
            });
        }
    });
    if cancel.load(Ordering::Relaxed) {
        warnings.push("Cancelled by user. Partial result.".into());
    }
    let mut dbs: Vec<DbInfo> = results.into_inner().unwrap_or_default();
    let cache_hits = hits.load(Ordering::Relaxed);
    let cache_misses = dbs.len().saturating_sub(cache_hits);

    // Duplicate hash: only files that share the same size are hashed.
    if opts.hash_duplicates && !cancel.load(Ordering::Relaxed) {
        let mut by_size: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
        for (i, db) in dbs.iter().enumerate() {
            if db.bytes > 0 && db.error.is_empty() {
                by_size.entry(db.bytes).or_default().push(i);
            }
        }
        let targets: Vec<usize> = by_size.into_values()
            .filter(|v| v.len() >= 2).flatten().collect();
        if !targets.is_empty() {
            let htotal = targets.len();
            let hnext = AtomicUsize::new(0);
            let hdone = AtomicUsize::new(0);
            let hashed: Mutex<Vec<(usize, String, String)>> = Mutex::new(Vec::new());
            let paths: Vec<String> = dbs.iter().map(|d| d.path.clone()).collect();
            let sizes: Vec<u64> = dbs.iter().map(|d| d.bytes).collect();
            let existing: Vec<String> = dbs.iter().map(|d| d.sha256.clone()).collect();
            std::thread::scope(|scope| {
                for _ in 0..workers.min(htotal.max(1)) {
                    scope.spawn(|| loop {
                        if cancel.load(Ordering::Relaxed) { return; }
                        let k = hnext.fetch_add(1, Ordering::Relaxed);
                        if k >= htotal { return; }
                        let i = targets[k];
                        if existing[i].is_empty() {
                            if let Some((hash, kind)) = hash_file(Path::new(&paths[i]), sizes[i], cancel) {
                                hashed.lock().unwrap().push((i, hash, kind.to_string()));
                            }
                        }
                        let d = hdone.fetch_add(1, Ordering::Relaxed) + 1;
                        progress(Progress {
                            phase: "hash".into(),
                            current: d,
                            total: htotal,
                            message: paths[i].clone(),
                        });
                    });
                }
            });
            for (i, hash, kind) in hashed.into_inner().unwrap_or_default() {
                dbs[i].sha256 = hash;
                dbs[i].hash_kind = kind;
            }
        }
    }

    dbs.sort_by(|a, b| b.bytes.cmp(&a.bytes));

    // Persist cache (app's own file only).
    if let Some(path) = &cache_path {
        if !cancel.load(Ordering::Relaxed) {
            for db in &dbs {
                if db.error.is_empty() {
                    cache.entries.insert(db.path.clone(), CacheEntry {
                        bytes: db.bytes,
                        modified_unix: db.modified_unix,
                        modified_nanos: db.modified_nanos,
                        wal_bytes: db.wal_bytes,
                        options_key: opt_key.clone(),
                        cached_unix: now_unix(),
                        db: db.clone(),
                    });
                }
            }
            save_cache(path, &mut cache, &mut warnings);
        }
    }

    let duplicate_groups = build_duplicate_groups(&dbs);
    let schema_comparisons = build_schema_comparisons(&dbs);
    let index_findings = build_index_findings(&dbs);
    let candidates = build_candidates(&dbs, &duplicate_groups, &index_findings);
    let cleanup_sql = generate_cleanup_sql(&dbs, &candidates, &index_findings);
    let snapshot = snapshot_from_dbs(&dbs);

    Report {
        generated_unix: now_unix(),
        total_bytes: dbs.iter().map(|d| d.bytes + d.wal_bytes).sum(),
        total_tables: dbs.iter().map(|d| d.tables.len()).sum(),
        dbs,
        candidates,
        duplicate_groups,
        schema_comparisons,
        index_findings,
        cleanup_sql,
        snapshot,
        scanned_files: scanned,
        truncated,
        workers_used: workers,
        cache_hits,
        cache_misses,
        elapsed_ms: started.elapsed().as_millis() as u64,
        warnings,
    }
}
