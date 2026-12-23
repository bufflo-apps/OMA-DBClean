# OMA-DBClean report (read-only preview) — EXAMPLE from sample DBs

> 샘플 DB 3개(ifo.db·apt.db·ifonly.db, prices/apt_trades 겹침을 일부러 넣음)로 만든 예시입니다. 실제 서버 DB 결과가 아닙니다.

- Databases: 3, total 26.1 MB, tables 9
- Nothing was deleted, moved, or modified. Estimates are upper bounds; overlaps may double-count.

## Cleanup candidates

### table 'prices' in 3 databases
- kind: table-overlap, confidence: medium, est. saving (upper bound): 8.6 MB
- same columns: true, rows close: false. If one copy is kept, the rest is a cleanup candidate (upper-bound estimate).
  - ~/sample/ifo.db :: prices (rows 30000, bytes 6488064)
  - ~/sample/apt.db :: prices (rows 29850, bytes 6459392)
  - ~/sample/ifonly.db :: prices (rows 12000, bytes 2600960)

### table 'apt_trades' in 2 databases
- kind: table-overlap, confidence: high, est. saving (upper bound): 4.0 MB
- same columns: true, rows close: true. If one copy is kept, the rest is a cleanup candidate (upper-bound estimate).
  - ~/sample/apt.db :: apt_trades (rows 20000, bytes 4329472)
  - ~/sample/ifonly.db :: apt_trades (rows 19500, bytes 4222976)

## Databases

### ~/sample/ifo.db
- size 7.8 MB, WAL 0 B, journal delete, free pages 0

| table | rows | size | date range | columns |
|---|---:|---:|---|---|
| prices | 30,000 | 6.2 MB | trade_date: 2026-01-15 ~ 2026-12-15 | code, trade_date, close, memo |
| news | 8,000 | 1.7 MB | published_at: 2026-12-01 ~ 2026-12-01 | id, published_at, title, body |
| watchlist | 15 | 4.0 KB |  | ticker, memo |

### ~/sample/apt.db
- size 11.7 MB, WAL 0 B, journal delete, free pages 0

| table | rows | size | date range | columns |
|---|---:|---:|---|---|
| prices | 29,850 | 6.2 MB | trade_date: 2026-01-15 ~ 2026-12-15 | code, trade_date, close, memo |
| apt_trades | 20,000 | 4.1 MB | trade_date: 2026-11-20 ~ 2026-11-20 | danji, trade_date, price, memo |
| danji | 46,000 | 1.4 MB |  | name, sido, sigungu |

### ~/sample/ifonly.db
- size 6.5 MB, WAL 0 B, journal delete, free pages 0

| table | rows | size | date range | columns |
|---|---:|---:|---|---|
| apt_trades | 19,500 | 4.0 MB | trade_date: 2026-11-20 ~ 2026-11-20 | danji, trade_date, price, memo |
| prices | 12,000 | 2.5 MB | trade_date: 2026-01-15 ~ 2026-12-15 | code, trade_date, close, memo |
| kr_admin_users | 2 | 4.0 KB |  | username, role, status |

## Suggested order
1. Decide which copy each program actually opens (same-name / table-overlap, high confidence first).
2. Stop collecting the same data in two places; keep one collector and let others read that DB.
3. Back up, then remove or archive the extra copy by hand. This program never deletes.
