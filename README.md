# OMA-DBClean

Read-only SQLite overlap analyzer for Bufflo's stock / apt / ifonly databases.
It shows what is duplicated and what could be cleaned up — **it never deletes,
moves, vacuums, or modifies any database.** Preview and report only.

## What it does

- Scan folders (or dropped `.db` files) for SQLite databases by file header,
  not just extension. Manual scan only; nothing runs automatically.
- Per database: file size, WAL size, journal mode, free pages, table list.
- Per table: row count, size (dbstat), columns, indexes, date-column min/max.
- Cleanup candidates, sorted by estimated saving (upper bound):
  - same table name in several databases (same columns / close row counts =
    likely the same collection stored twice)
  - same database file name in several places
  - free pages inside a file (VACUUM candidate, not run here)
  - large WAL side files, backup-looking file names, many empty tables
- Markdown report export (saved only when you press the save button).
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


## v2 (2026-12-23)

Adds known-table candidates from the source audit of sqlite/ifonly/apt/treemap/musenews against report.zip: unused tables, collect-only tables (collected but never read), archive tables, and retention candidates. Still read-only preview; nothing is deleted or modified. Use v2 only; do not build v1.

## v3 (2026-12-23)

Progress status window for long work (task name, current item, real % with bar and done/total where known, indeterminate bar where not — never a fake %), plus completion and failure notifications. Existing preview/confirm flows, design, menus and features unchanged; nothing runs automatically. Previous version v2 should not be built.
