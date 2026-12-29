# OMA-DBClean report (read-only preview) — EXAMPLE from sample DBs

> 샘플 DB 4개(ifo.db·ifo-backup-20261220.db 복사본·apt.db·ifonly.db, 겹침·중복 인덱스·스키마 차이를 일부러 넣음)를 v5로 실제 스캔한 예시입니다. 실제 서버 DB 결과가 아닙니다.

- Generated: 2026-12-28T03:07:00.000Z
- Databases: 4, total 12.6 MB, tables 13
- Workers: 4, cache hits: 4, re-read: 0, elapsed: 0.1s
- Nothing was deleted, moved, or modified. Estimates are upper bounds; overlaps may double-count.

## Cleanup candidates

### identical database file x2 (full hash)
- kind: duplicate-file, confidence: high, est. saving (upper bound): 3.2 MB
- SHA-256 of the whole file matches. Keeping one copy is enough; confirm which path the program opens.
  - ~/sample/ifo-backup-20261220.db
  - ~/sample/ifo.db

### ifo-backup-20261220.db: looks like a backup/copy
- kind: backup-like, confidence: low, est. saving (upper bound): 3.2 MB
- File name suggests a backup or dated copy. Confirm it is still needed.
  - ~/sample/ifo-backup-20261220.db

### table 'prices' in 4 databases
- kind: table-overlap, confidence: low, est. saving (upper bound): 1.8 MB
- same schema: false, rows close: false. If one copy is kept, the rest is a cleanup candidate (upper-bound estimate).
  - ~/sample/apt.db :: prices (rows 29850, bytes 782336)
  - ~/sample/ifo-backup-20261220.db :: prices (rows 30000, bytes 786432)
  - ~/sample/ifo.db :: prices (rows 30000, bytes 786432)
  - ~/sample/ifonly.db :: prices (rows 12000, bytes 335872)

### apt.db :: raw_trade (collect-only)
- kind: collect-only, confidence: high, est. saving (upper bound): 1.2 MB
- apt collects the plain trade API here, but deal is built from raw_trade_dev + raw_rent only.
  - ~/sample/apt.db :: raw_trade (rows 4000, bytes 1265664)

### table 'apt_trades' in 2 databases
- kind: table-overlap, confidence: high, est. saving (upper bound): 872.0 KB
- same schema: true, rows close: true. If one copy is kept, the rest is a cleanup candidate (upper-bound estimate).
  - ~/sample/apt.db :: apt_trades (rows 8000, bytes 917504)
  - ~/sample/ifonly.db :: apt_trades (rows 7800, bytes 892928)

### table 'news' in 2 databases
- kind: table-overlap, confidence: high, est. saving (upper bound): 712.0 KB
- same schema: true, rows close: true. If one copy is kept, the rest is a cleanup candidate (upper-bound estimate).
  - ~/sample/ifo-backup-20261220.db :: news (rows 3000, bytes 729088)
  - ~/sample/ifo.db :: news (rows 3000, bytes 729088)

### index 'idx_prices_code_dup' on prices
- kind: duplicate-index, confidence: high, est. saving (upper bound): 420.0 KB
- Same columns (code) as index 'idx_prices_code'. One of them can be dropped.
  - ~/sample/apt.db :: idx_prices_code_dup

### index 'idx_prices_code_dup' on prices
- kind: duplicate-index, confidence: high, est. saving (upper bound): 420.0 KB
- Same columns (code) as index 'idx_prices_code'. One of them can be dropped.
  - ~/sample/ifo-backup-20261220.db :: idx_prices_code_dup

### index 'idx_prices_code_dup' on prices
- kind: duplicate-index, confidence: high, est. saving (upper bound): 420.0 KB
- Same columns (code) as index 'idx_prices_code'. One of them can be dropped.
  - ~/sample/ifo.db :: idx_prices_code_dup

### index 'idx_prices_code_dup' on prices
- kind: duplicate-index, confidence: high, est. saving (upper bound): 168.0 KB
- Same columns (code) as index 'idx_prices_code'. One of them can be dropped.
  - ~/sample/ifonly.db :: idx_prices_code_dup

### table 'asset_technicals' in 2 databases
- kind: table-overlap, confidence: high, est. saving (upper bound): 128.0 KB
- same schema: true, rows close: true. If one copy is kept, the rest is a cleanup candidate (upper-bound estimate).
  - ~/sample/ifo-backup-20261220.db :: asset_technicals (rows 5000, bytes 131072)
  - ~/sample/ifo.db :: asset_technicals (rows 5000, bytes 131072)

### table 'asset_caps' in 2 databases
- kind: table-overlap, confidence: high, est. saving (upper bound): 4.0 KB
- same schema: true, rows close: true. If one copy is kept, the rest is a cleanup candidate (upper-bound estimate).
  - ~/sample/ifo-backup-20261220.db :: asset_caps (rows 0, bytes 4096)
  - ~/sample/ifo.db :: asset_caps (rows 0, bytes 4096)

### ifo-backup-20261220.db :: asset_caps (unused-table)
- kind: unused-table, confidence: high, est. saving (upper bound): 4.0 KB
- No source reads or writes this table.
  - ~/sample/ifo-backup-20261220.db :: asset_caps (rows 0, bytes 4096)

### ifo.db :: asset_caps (unused-table)
- kind: unused-table, confidence: high, est. saving (upper bound): 4.0 KB
- No source reads or writes this table.
  - ~/sample/ifo.db :: asset_caps (rows 0, bytes 4096)

### ifo-backup-20261220.db :: asset_technicals (retention-table)
- kind: retention-table, confidence: low, est. saving (upper bound): 0 B
- Derived indicators, recomputable from daily bars. Retention/recompute decision, not unused.
  - ~/sample/ifo-backup-20261220.db :: asset_technicals (rows 5000, bytes 131072)

### ifo.db :: asset_technicals (retention-table)
- kind: retention-table, confidence: low, est. saving (upper bound): 0 B
- Derived indicators, recomputable from daily bars. Retention/recompute decision, not unused.
  - ~/sample/ifo.db :: asset_technicals (rows 5000, bytes 131072)

## Duplicate files (content hash)

### 2 x 3.2 MB (full hash)
- sha256: 295eeea7fb39fa63d41ff2dd08522876aed97fa95de0e799403b130314cb264a
- wasted if one copy is kept: 3.2 MB
  - ~/sample/ifo-backup-20261220.db
  - ~/sample/ifo.db

## Schema comparison (same table across databases)

### prices — DIFFERS
- column 'memo' exists in 1 of 4 databases
- columns: code TEXT, trade_date TEXT, close REAL
  - ~/sample/apt.db
  - ~/sample/ifo-backup-20261220.db
  - ~/sample/ifo.db
- columns: code TEXT, trade_date TEXT, close REAL, memo TEXT
  - ~/sample/ifonly.db

### apt_trades — identical
- columns: danji TEXT, trade_date TEXT, price INTEGER, memo TEXT
  - ~/sample/apt.db
  - ~/sample/ifonly.db

### asset_caps — identical
- columns: code TEXT, cap REAL
  - ~/sample/ifo-backup-20261220.db
  - ~/sample/ifo.db

### asset_technicals — identical
- columns: code TEXT, trade_date TEXT, rsi REAL
  - ~/sample/ifo-backup-20261220.db
  - ~/sample/ifo.db

### news — identical
- columns: id INTEGER PK, published_at TEXT, title TEXT, body TEXT
  - ~/sample/ifo-backup-20261220.db
  - ~/sample/ifo.db

## Index findings
- [duplicate-index] ~/sample/apt.db :: prices :: idx_prices_code_dup (420.0 KB) — Same columns (code) as index 'idx_prices_code'. One of them can be dropped.
- [duplicate-index] ~/sample/ifo-backup-20261220.db :: prices :: idx_prices_code_dup (420.0 KB) — Same columns (code) as index 'idx_prices_code'. One of them can be dropped.
- [duplicate-index] ~/sample/ifo.db :: prices :: idx_prices_code_dup (420.0 KB) — Same columns (code) as index 'idx_prices_code'. One of them can be dropped.
- [duplicate-index] ~/sample/ifonly.db :: prices :: idx_prices_code_dup (168.0 KB) — Same columns (code) as index 'idx_prices_code'. One of them can be dropped.

## Integrity
- ~/sample/apt.db: ok
- ~/sample/ifo-backup-20261220.db: ok
- ~/sample/ifo.db: ok
- ~/sample/ifonly.db: ok

## Databases

### ~/sample/apt.db
- size 4.4 MB, WAL 0 B, journal delete, free pages 0, integrity ok, from cache
- schema hash 6868467721d4ed29d71c0c0256d3aa460864ad37b69ac97c9f378679f78698eb

| table | rows | size | date range | columns |
|---|---:|---:|---|---|
| raw_trade | 4,000 | 1.2 MB |  | payload |
| apt_trades | 8,000 | 896.0 KB | trade_date: 2026-11-20 ~ 2026-11-20 | danji, trade_date, price, memo |
| prices | 29,850 | 764.0 KB | trade_date: 2026-01-01 ~ 2026-12-28 | code, trade_date, close |

| index | table | columns | size | unique |
|---|---|---|---:|---|
| idx_prices_code_date | prices | code, trade_date | 788.0 KB |  |
| idx_prices_code_dup | prices | code | 420.0 KB |  |
| idx_prices_code | prices | code | 420.0 KB |  |

### ~/sample/ifo-backup-20261220.db
- size 3.2 MB, WAL 0 B, journal delete, free pages 0, integrity ok, from cache
- schema hash a697a5c10ec603e318f17bd5a895062b12878596670916aac22db5cfa776ec9b, file hash (full) 295eeea7fb39fa63d41ff2dd08522876aed97fa95de0e799403b130314cb264a

| table | rows | size | date range | columns |
|---|---:|---:|---|---|
| prices | 30,000 | 768.0 KB | trade_date: 2026-01-01 ~ 2026-12-28 | code, trade_date, close |
| news | 3,000 | 712.0 KB | published_at: 2026-12-01 ~ 2026-12-01 | id, published_at, title, body |
| asset_technicals | 5,000 | 128.0 KB | trade_date: 2026-12-01 ~ 2026-12-01 | code, trade_date, rsi |
| asset_caps | 0 | 4.0 KB |  | code, cap |

| index | table | columns | size | unique |
|---|---|---|---:|---|
| idx_prices_code_date | prices | code, trade_date | 788.0 KB |  |
| idx_prices_code_dup | prices | code | 420.0 KB |  |
| idx_prices_code | prices | code | 420.0 KB |  |

### ~/sample/ifo.db
- size 3.2 MB, WAL 0 B, journal delete, free pages 0, integrity ok, from cache
- schema hash a697a5c10ec603e318f17bd5a895062b12878596670916aac22db5cfa776ec9b, file hash (full) 295eeea7fb39fa63d41ff2dd08522876aed97fa95de0e799403b130314cb264a

| table | rows | size | date range | columns |
|---|---:|---:|---|---|
| prices | 30,000 | 768.0 KB | trade_date: 2026-01-01 ~ 2026-12-28 | code, trade_date, close |
| news | 3,000 | 712.0 KB | published_at: 2026-12-01 ~ 2026-12-01 | id, published_at, title, body |
| asset_technicals | 5,000 | 128.0 KB | trade_date: 2026-12-01 ~ 2026-12-01 | code, trade_date, rsi |
| asset_caps | 0 | 4.0 KB |  | code, cap |

| index | table | columns | size | unique |
|---|---|---|---:|---|
| idx_prices_code_date | prices | code, trade_date | 788.0 KB |  |
| idx_prices_code_dup | prices | code | 420.0 KB |  |
| idx_prices_code | prices | code | 420.0 KB |  |

### ~/sample/ifonly.db
- size 1.8 MB, WAL 0 B, journal delete, free pages 0, integrity ok, from cache
- schema hash 59ac64df615628a80f441be2f6b6e953076189c33bef4fc2941a5cec5f16a427

| table | rows | size | date range | columns |
|---|---:|---:|---|---|
| apt_trades | 7,800 | 872.0 KB | trade_date: 2026-11-20 ~ 2026-11-20 | danji, trade_date, price, memo |
| prices | 12,000 | 328.0 KB | trade_date: 2026-01-01 ~ 2026-12-28 | code, trade_date, close, memo |

| index | table | columns | size | unique |
|---|---|---|---:|---|
| idx_prices_code_date | prices | code, trade_date | 312.0 KB |  |
| idx_prices_code_dup | prices | code | 168.0 KB |  |
| idx_prices_code | prices | code | 168.0 KB |  |

## Cleanup SQL (generated only, never executed by this program)

```sql
-- OMA-DBClean cleanup SQL (generated only - this program never executes it)
-- Review each block, back up the database first, stop the owning program,
-- then uncomment only the statements you approve and run them yourself:
--   sqlite3 "<db path>" < this-file.sql
-- Every statement below is commented out on purpose.

-- ===== duplicate / redundant indexes =====

-- database: ~/sample/apt.db
-- duplicate-index on prices (430080 bytes): Same columns (code) as index 'idx_prices_code'. One of them can be dropped.
-- DROP INDEX IF EXISTS "idx_prices_code_dup";

-- database: ~/sample/ifo-backup-20261220.db
-- duplicate-index on prices (430080 bytes): Same columns (code) as index 'idx_prices_code'. One of them can be dropped.
-- DROP INDEX IF EXISTS "idx_prices_code_dup";

-- database: ~/sample/ifo.db
-- duplicate-index on prices (430080 bytes): Same columns (code) as index 'idx_prices_code'. One of them can be dropped.
-- DROP INDEX IF EXISTS "idx_prices_code_dup";

-- database: ~/sample/ifonly.db
-- duplicate-index on prices (172032 bytes): Same columns (code) as index 'idx_prices_code'. One of them can be dropped.
-- DROP INDEX IF EXISTS "idx_prices_code_dup";

-- ===== ~/sample/apt.db =====
-- collect-only raw_trade (rows 4000, bytes 1265664): apt collects the plain trade API here, but deal is built from raw_trade_dev + raw_rent only.
-- DROP TABLE IF EXISTS "raw_trade";

-- ===== ~/sample/ifo-backup-20261220.db =====
-- retention asset_technicals: Derived indicators, recomputable from daily bars. Retention/recompute decision, not unused.
-- DELETE FROM "asset_technicals" WHERE "trade_date" < 'YYYY-MM-DD'; -- set the retention date yourself
-- unused-table asset_caps (rows 0, bytes 4096): No source reads or writes this table.
-- DROP TABLE IF EXISTS "asset_caps";

-- ===== ~/sample/ifo.db =====
-- retention asset_technicals: Derived indicators, recomputable from daily bars. Retention/recompute decision, not unused.
-- DELETE FROM "asset_technicals" WHERE "trade_date" < 'YYYY-MM-DD'; -- set the retention date yourself
-- unused-table asset_caps (rows 0, bytes 4096): No source reads or writes this table.
-- DROP TABLE IF EXISTS "asset_caps";

-- ===== decide by hand (no SQL generated for these) =====
-- [duplicate-file] identical database file x2 (full hash) (est. saving up to 3321856 bytes, confidence high)
--   ~/sample/ifo-backup-20261220.db
--   ~/sample/ifo.db
-- [backup-like] ifo-backup-20261220.db: looks like a backup/copy (est. saving up to 3321856 bytes, confidence low)
--   ~/sample/ifo-backup-20261220.db
-- [table-overlap] table 'prices' in 4 databases (est. saving up to 1904640 bytes, confidence low)
--   ~/sample/apt.db :: prices (rows 29850, bytes 782336)
--   ~/sample/ifo-backup-20261220.db :: prices (rows 30000, bytes 786432)
--   ~/sample/ifo.db :: prices (rows 30000, bytes 786432)
--   ~/sample/ifonly.db :: prices (rows 12000, bytes 335872)
-- [table-overlap] table 'apt_trades' in 2 databases (est. saving up to 892928 bytes, confidence high)
--   ~/sample/apt.db :: apt_trades (rows 8000, bytes 917504)
--   ~/sample/ifonly.db :: apt_trades (rows 7800, bytes 892928)
-- [table-overlap] table 'news' in 2 databases (est. saving up to 729088 bytes, confidence high)
--   ~/sample/ifo-backup-20261220.db :: news (rows 3000, bytes 729088)
--   ~/sample/ifo.db :: news (rows 3000, bytes 729088)
-- [table-overlap] table 'asset_technicals' in 2 databases (est. saving up to 131072 bytes, confidence high)
--   ~/sample/ifo-backup-20261220.db :: asset_technicals (rows 5000, bytes 131072)
--   ~/sample/ifo.db :: asset_technicals (rows 5000, bytes 131072)
-- [table-overlap] table 'asset_caps' in 2 databases (est. saving up to 4096 bytes, confidence high)
--   ~/sample/ifo-backup-20261220.db :: asset_caps (rows 0, bytes 4096)
--   ~/sample/ifo.db :: asset_caps (rows 0, bytes 4096)
```

## Suggested order
1. Decide which copy each program actually opens (duplicate-file / same-name / table-overlap, high confidence first).
2. Stop collecting the same data in two places; keep one collector and let others read that DB.
3. Back up, then remove or archive the extra copy by hand. This program never deletes.
