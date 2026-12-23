use omadbclean_core::{scan, ScanOptions};
use rusqlite::Connection;
use std::sync::atomic::AtomicBool;

fn make_db(dir: &std::path::Path, name: &str, rows: i64) {
    let conn = Connection::open(dir.join(name)).unwrap();
    conn.execute_batch("CREATE TABLE prices (code TEXT, trade_date TEXT, close REAL); CREATE TABLE meta (k TEXT);").unwrap();
    for i in 0..rows {
        conn.execute("INSERT INTO prices VALUES (?1, '2026-12-23', 100.0)", [format!("A{}", i)]).unwrap();
    }
}

#[test]
fn finds_overlap_read_only() {
    let dir = std::env::temp_dir().join(format!("omadbclean-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    make_db(&dir, "ifo.db", 50);
    make_db(&dir, "apt.db", 50);
    let before: Vec<u64> = ["ifo.db", "apt.db"].iter()
        .map(|n| std::fs::metadata(dir.join(n)).unwrap().len()).collect();
    let opts = ScanOptions { paths: vec![dir.display().to_string()], ..Default::default() };
    let report = scan(&opts, &AtomicBool::new(false), |_| {});
    assert_eq!(report.dbs.len(), 2);
    assert!(report.candidates.iter().any(|c| c.kind == "table-overlap" && c.confidence == "high"));
    let after: Vec<u64> = ["ifo.db", "apt.db"].iter()
        .map(|n| std::fs::metadata(dir.join(n)).unwrap().len()).collect();
    assert_eq!(before, after, "read-only scan must not change db files");
    let _ = std::fs::remove_dir_all(&dir);
}
