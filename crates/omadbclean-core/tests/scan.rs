use omadbclean_core::{
    clear_cache, diff_snapshot_json, diff_snapshots, scan, IntegrityMode, ScanOptions,
};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

fn test_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("omadbclean-test-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_db(dir: &Path, name: &str, rows: i64) {
    let conn = Connection::open(dir.join(name)).unwrap();
    conn.execute_batch(
        "CREATE TABLE prices (code TEXT, trade_date TEXT, close REAL);
         CREATE TABLE meta (k TEXT);
         CREATE TABLE asset_caps (code TEXT, cap REAL);",
    )
    .unwrap();
    for i in 0..rows {
        conn.execute(
            "INSERT INTO prices VALUES (?1, '2026-12-23', 100.0)",
            [format!("A{}", i)],
        )
        .unwrap();
    }
}

fn opts_for(dir: &Path) -> ScanOptions {
    ScanOptions {
        paths: vec![dir.display().to_string()],
        cache_path: Some(dir.join("cache").join("scan-cache.json").display().to_string()),
        ..Default::default()
    }
}

#[test]
fn finds_overlap_read_only() {
    let dir = test_dir("overlap");
    make_db(&dir, "ifo.db", 50);
    make_db(&dir, "apt.db", 50);
    let before: Vec<Vec<u8>> = ["ifo.db", "apt.db"]
        .iter()
        .map(|n| std::fs::read(dir.join(n)).unwrap())
        .collect();
    let report = scan(&opts_for(&dir), &AtomicBool::new(false), |_| {});
    assert_eq!(report.dbs.len(), 2);
    assert!(report.candidates.iter().any(|c| c.kind == "table-overlap" && c.confidence == "high"));
    // Known unused table from the source audit is still reported.
    assert!(report.candidates.iter().any(|c| c.kind == "unused-table"));
    let after: Vec<Vec<u8>> = ["ifo.db", "apt.db"]
        .iter()
        .map(|n| std::fs::read(dir.join(n)).unwrap())
        .collect();
    assert_eq!(before, after, "read-only scan must not change db files byte for byte");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parallel_cache_and_integrity() {
    let dir = test_dir("cache");
    for i in 0..6 {
        make_db(&dir, &format!("db{}.db", i), 20 + i);
    }
    let mut opts = opts_for(&dir);
    opts.workers = 4;
    let first = scan(&opts, &AtomicBool::new(false), |_| {});
    assert_eq!(first.dbs.len(), 6);
    assert!(first.workers_used >= 1 && first.workers_used <= 4);
    assert_eq!(first.cache_hits, 0);
    assert!(first.dbs.iter().all(|d| d.integrity == "ok"), "quick_check ok: {:?}",
        first.dbs.iter().map(|d| &d.integrity).collect::<Vec<_>>());
    assert!(first.dbs.iter().all(|d| d.schema_hash.len() == 64));

    // Second scan: unchanged files come from the app's own cache.
    let second = scan(&opts, &AtomicBool::new(false), |_| {});
    assert_eq!(second.cache_hits, 6, "all unchanged dbs should hit the cache");
    assert!(second.dbs.iter().all(|d| d.from_cache));

    // Touch one database: only that one misses.
    {
        let conn = Connection::open(dir.join("db0.db")).unwrap();
        conn.execute("INSERT INTO meta VALUES ('x')", []).unwrap();
    }
    let third = scan(&opts, &AtomicBool::new(false), |_| {});
    assert_eq!(third.cache_hits, 5);
    assert_eq!(third.cache_misses, 1);

    // Clearing removes only the cache file.
    let cache_path = dir.join("cache").join("scan-cache.json");
    assert!(cache_path.exists());
    let msg = clear_cache(Some(&cache_path.display().to_string())).unwrap();
    assert!(msg.contains("cache cleared"));
    assert!(!cache_path.exists());
    assert!(dir.join("db0.db").exists(), "database must never be touched");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_hash_and_schema_compare() {
    let dir = test_dir("dup");
    make_db(&dir, "main.db", 80);
    std::fs::copy(dir.join("main.db"), dir.join("main-copy.db")).unwrap();
    // Same table name, different schema.
    {
        let conn = Connection::open(dir.join("other.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE prices (code TEXT, trade_date TEXT, close REAL, memo TEXT);
             INSERT INTO prices VALUES ('A', '2026-12-23', 1.0, 'm');",
        )
        .unwrap();
    }
    let report = scan(&opts_for(&dir), &AtomicBool::new(false), |_| {});
    assert_eq!(report.duplicate_groups.len(), 1, "exact copy must be one duplicate group");
    let g = &report.duplicate_groups[0];
    assert_eq!(g.hash_kind, "full");
    assert_eq!(g.paths.len(), 2);
    assert_eq!(g.wasted_bytes, g.bytes_each);
    assert!(report.candidates.iter().any(|c| c.kind == "duplicate-file" && c.confidence == "high"));

    let prices = report.schema_comparisons.iter().find(|c| c.table == "prices").unwrap();
    assert!(!prices.identical, "memo column makes the schema differ");
    assert_eq!(prices.variants.len(), 2);
    assert!(prices.differences.iter().any(|d| d.contains("memo")), "{:?}", prices.differences);
    let meta = report.schema_comparisons.iter().find(|c| c.table == "meta").unwrap();
    assert!(meta.identical);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn index_analysis_and_cleanup_sql_never_executes() {
    let dir = test_dir("idx");
    {
        let conn = Connection::open(dir.join("idx.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE t (a TEXT, b TEXT, c TEXT);
             CREATE INDEX idx_t_a ON t(a);
             CREATE INDEX idx_t_a_dup ON t(a);
             CREATE INDEX idx_t_ab ON t(a, b);
             CREATE TABLE asset_quotes (code TEXT);",
        )
        .unwrap();
        for i in 0..200 {
            conn.execute("INSERT INTO t VALUES (?1, ?2, 'x')",
                [format!("a{}", i), format!("b{}", i)]).unwrap();
        }
    }
    let before = std::fs::read(dir.join("idx.db")).unwrap();
    let mut opts = opts_for(&dir);
    opts.integrity = IntegrityMode::Full;
    let report = scan(&opts, &AtomicBool::new(false), |_| {});
    assert!(report.index_findings.iter().any(|f| f.kind == "duplicate-index"),
        "{:?}", report.index_findings);
    assert!(report.candidates.iter().any(|c| c.kind == "duplicate-index"));
    assert_eq!(report.dbs[0].fk_violations, Some(0));

    let sql = &report.cleanup_sql;
    assert!(sql.contains("never executes"));
    assert!(sql.contains("-- DROP INDEX IF EXISTS \"idx_t_a_dup\";"), "{}", sql);
    assert!(sql.contains("-- DROP TABLE IF EXISTS \"asset_quotes\";"), "{}", sql);
    // Every executable statement must be commented out.
    for line in sql.lines() {
        let t = line.trim();
        assert!(
            t.is_empty() || t.starts_with("--"),
            "uncommented statement in generated SQL: {}", line
        );
    }
    let after = std::fs::read(dir.join("idx.db")).unwrap();
    assert_eq!(before, after, "generating SQL must not change the database");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn snapshot_diff() {
    let dir = test_dir("snap");
    make_db(&dir, "a.db", 10);
    let first = scan(&opts_for(&dir), &AtomicBool::new(false), |_| {});
    let old_json = serde_json::to_string(&first.snapshot).unwrap();

    {
        let conn = Connection::open(dir.join("a.db")).unwrap();
        conn.execute_batch("CREATE TABLE extra (x TEXT); INSERT INTO prices VALUES ('Z', '2026-12-28', 1.0);")
            .unwrap();
    }
    make_db(&dir, "b.db", 5);
    let second = scan(&opts_for(&dir), &AtomicBool::new(false), |_| {});

    let diff = diff_snapshots(&first.snapshot, &second.snapshot);
    assert_eq!(diff.added_dbs.len(), 1);
    assert!(diff.removed_dbs.is_empty());
    assert_eq!(diff.changed_dbs.len(), 1);
    let changed = &diff.changed_dbs[0];
    assert!(changed.schema_changed);
    assert!(changed.tables_added.iter().any(|t| t == "extra"));
    assert!(changed.row_changes.iter().any(|r| r.contains("prices")), "{:?}", changed.row_changes);

    // Same diff through the JSON entry point used by the UI.
    let diff2 = diff_snapshot_json(&old_json, &second.snapshot).unwrap();
    assert_eq!(diff2.added_dbs.len(), 1);
    assert!(diff_snapshot_json("not json", &second.snapshot).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_file_does_not_crash_scan() {
    let dir = test_dir("corrupt");
    make_db(&dir, "good.db", 10);
    // SQLite header + garbage body.
    let mut bytes = b"SQLite format 3\0".to_vec();
    bytes.extend(std::iter::repeat(0xA5u8).take(8192));
    std::fs::write(dir.join("broken.db"), &bytes).unwrap();
    let report = scan(&opts_for(&dir), &AtomicBool::new(false), |_| {});
    assert_eq!(report.dbs.len(), 2);
    let broken = report.dbs.iter().find(|d| d.name == "broken.db").unwrap();
    assert!(
        !broken.error.is_empty() || broken.integrity != "ok",
        "broken db must be reported, got integrity={} error={}", broken.integrity, broken.error
    );
    let good = report.dbs.iter().find(|d| d.name == "good.db").unwrap();
    assert_eq!(good.integrity, "ok");
    let _ = std::fs::remove_dir_all(&dir);
}
