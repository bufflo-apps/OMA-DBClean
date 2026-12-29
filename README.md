# OMA-DBClean

Read-only SQLite overlap analyzer for Bufflo's stock / apt / ifonly databases.
It shows what is duplicated and what could be cleaned up — **it never deletes,
moves, vacuums, or modifies any database.** Preview and report only.

## What it does

- Scan folders (or dropped `.db` files) for SQLite databases by file header,
  not just extension. Manual scan only; nothing runs automatically.
- **Parallel analysis** with a worker count (auto / 1 / 2 / 4 / 8), real
  progress %, current file, and cancel.
- **Scan cache**: unchanged databases (same size + mtime + WAL size) are not
  re-read. The cache is this app's own file under `~/.cache/omadbclean/`,
  never next to a database, and can be cleared with one button.
- **Duplicate file hash**: files that share the same size are SHA-256 hashed
  (full hash up to 256 MiB, sampled blocks for larger files, labelled as
  sampled) so identical copies are proven, not guessed.
- **Schema comparison**: the same table name across databases is compared
  column by column (name / type / NOT NULL / primary key / index set), and
  every database gets a whole-schema hash.
- **Integrity check**: `quick_check` by default, full `integrity_check` plus
  foreign-key violation count as an option, or off.
- **Index analysis**: duplicate indexes, redundant prefix indexes, indexes
  larger than their table, and tables with many indexes.
- **Snapshot compare**: save a scan snapshot (JSON) and later diff a new scan
  against it — added / removed / changed databases, schema changes, table
  add/remove, row-count changes.
- **Cleanup SQL generation only**: a review script with every statement
  commented out (drop duplicate index/table, retention DELETE template,
  VACUUM / WAL checkpoint notes). This program never executes it; you review,
  back up, uncomment, and run it yourself.
- Per database: file size, WAL size, journal mode, free pages, integrity,
  schema hash, file hash, table list.
- Per table: row count, size (dbstat), columns, indexes, date-column min/max.
- Cleanup candidates, sorted by estimated saving (upper bound):
  - identical database files (content hash)
  - same table name in several databases (same schema / close row counts =
    likely the same collection stored twice)
  - same database file name in several places
  - duplicate / redundant indexes, integrity problems
  - free pages inside a file (VACUUM candidate, not run here)
  - large WAL side files, backup-looking file names, many empty tables
  - known unused / collect-only / archive / retention tables (source audit)
- Markdown report export including duplicates, schema comparison, index
  findings, integrity, snapshot diff, and the generated cleanup SQL
  (saved only when you press the save button).
- 10 common themes, English default / Korean saved, version at bottom right.

Databases are opened with `SQLITE_OPEN_READ_ONLY` and `PRAGMA query_only=ON`.
Note: opening a WAL database read-only may create/update the small `-shm`
index file next to it; the database file itself is not modified.

## Build / install

```sh
./build-appimage.sh --install-deps --install
```

## 한국어

stock·apt·ifonly처럼 비슷한 데이터를 중복 수집한 DB들을 **읽기 전용**으로
분석해, 어떤 테이블이 겹치고 무엇을 정리하면 되는지 후보와 절약 추정치를
보여주는 프로그램입니다. 삭제·이동·VACUUM은 하지 않습니다. 미리보기와
보고서 저장만 합니다. 폴더를 추가하고 분석 버튼을 눌러야만 동작합니다.

v5에서 추가된 것: 병렬 분석(작업 수 선택), 스캔 캐시(안 바뀐 DB는 다시
안 읽음, 캐시는 `~/.cache/omadbclean/`의 이 프로그램 파일만), 같은 크기
파일의 SHA-256 중복 해시(256MiB 초과는 샘플 해시로 표시), DB끼리 같은
테이블 스키마 비교, 무결성 검사(빠른/전체+외래키/끄기), 인덱스 분석
(중복·앞부분 겹침·큰 인덱스), 스냅샷 저장과 비교, 정리 SQL 생성만
(전부 주석 처리, 실행은 직접 검토 후 수동). 전부 읽기 전용 유지입니다.

## v5 (2026-12-28)

Parallel analysis, scan cache, duplicate-file SHA-256 hash, schema
comparison, integrity check, index analysis, snapshot save/compare, and
cleanup SQL generation (commented out, never executed). Still read-only;
nothing is deleted or modified. **Build v5 only; do not build v4 or below.**

## v4 (2026-12-24)

Display name unified to OMA-DBClean (OMA- distribution naming). No functional
change. Do not build.

## v3 (2026-12-23)

Progress status window for long work (task name, current item, real % with bar and done/total where known, indeterminate bar where not — never a fake %), plus completion and failure notifications. Existing preview/confirm flows, design, menus and features unchanged; nothing runs automatically. Do not build.

## v2 (2026-12-23)

Adds known-table candidates from the source audit of sqlite/ifonly/apt/treemap/musenews against report.zip: unused tables, collect-only tables (collected but never read), archive tables, and retention candidates. Still read-only preview; nothing is deleted or modified. Do not build.
