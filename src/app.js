'use strict';
const THEMES = [['caramel','Cafe Caramel'],['black','Black'],['dark-green','Dark Green'],['navy','Navy'],['dark-gray','Dark Gray'],['light-gray','Light Gray'],['slate','Slate Blue'],['beige-pink','Beige Pink'],['lavender','Lavender'],['clean-white','Clean White']];
const I18N = {
  en: {scan:'▶ Analyze databases',cancel:'Cancel',readOnly:'READ-ONLY · preview only, nothing is deleted',folders:'Folders / DB files to scan',add:'Add',dropHint:'Drag & drop folders or .db files here, or type a path.',presets:'Quick add',options:'Options',recursive:'Include subfolders',countRows:'Count rows per table (slower on huge DBs)',dateRange:'Date column min/max',
    hashDup:'Duplicate file hash (same-size files only)',indexAnalysis:'Index analysis (duplicate / redundant indexes)',useCache:'Use scan cache (unchanged DBs are not re-read)',integrity:'Integrity check',integrityOff:'Off',integrityQuick:'Quick (quick_check)',integrityFull:'Full (+ foreign keys)',workers:'Parallel workers',workersAuto:'Auto',clearCache:'Clear scan cache',
    tabCandidates:'Cleanup candidates',tabDbs:'Databases',tabTables:'Tables',tabDuplicates:'Duplicate files',tabSchema:'Schema compare',tabIndexes:'Indexes',tabSnapshot:'Snapshot',tabSql:'Cleanup SQL',tabReport:'Report',searchPh:'Search table / DB name',ready:'Add folders, then press “Analyze databases”. Nothing is changed or deleted.',saveReport:'Save report (.md)',working:'Analyzing (read-only)…',
    copySql:'Copy SQL',saveSql:'Save SQL (.sql)',saveSnapshot:'Save snapshot',compareSnapshot:'Compare with this file',
    needPath:'Add at least one folder or DB file first.',scanning:'Analyzing…',done:(n,s)=>`Done: ${n} databases, ${s} total. Preview only — nothing was changed.`,failed:'Failed: ',saved:'Saved: ',noData:'No result yet. Run the analysis first.',estSaving:'est. saving (upper bound)',confidence:'confidence',high:'high',medium:'medium',low:'low',dbCount:'databases',totalSize:'total size',tableCount:'tables',candidateCount:'candidates',estTotal:'est. saving total (upper bound, overlaps double-counted)',
    cacheInfo:(h,m,w,ms)=>`cache hits ${h} / re-read ${m} · workers ${w} · ${(ms/1000).toFixed(1)}s`,cacheCleared:'Scan cache cleared (only this app’s cache file).',copied:'Cleanup SQL copied. It is never executed by this program.',
    dupNone:'No identical files found (same-size files were hashed).',dupWasted:'wasted if one copy is kept',hashFull:'full SHA-256',hashSampled:'sampled hash (large file blocks)',
    schemaSame:'identical schema',schemaDiff:'schema differs',schemaNone:'No table name is shared between databases.',
    indexNone:'No index problems found.',snapshotHint:'Save the current scan as a snapshot file, then later compare a new scan against that file. Only the snapshot file you name is written/read.',
    snapshotNone:'No comparison yet. Save a snapshot, scan again later, then press “Compare with this file”.',
    sqlHint:'Generated for manual review only. Every statement is commented out; this program never executes it.',
    addedDbs:'added DBs',removedDbs:'removed DBs',changedDbs:'changed DBs',unchangedDbs:'unchanged DBs',schemaChanged:'schema changed',tablesAdded:'tables added',tablesRemoved:'tables removed',fromCache:'cache',integrityCol:'Integrity',hashCol:'Hash'},
  ko: {scan:'▶ DB 분석',cancel:'취소',readOnly:'읽기 전용 · 미리보기만, 아무것도 지우지 않음',folders:'스캔할 폴더 / DB 파일',add:'추가',dropHint:'폴더나 .db 파일을 끌어다 놓거나 경로를 입력하세요.',presets:'빠른 추가',options:'옵션',recursive:'하위 폴더 포함',countRows:'테이블별 행수 세기 (큰 DB는 느림)',dateRange:'날짜 칸 최소/최대',
    hashDup:'중복 파일 해시 (같은 크기 파일만)',indexAnalysis:'인덱스 분석 (중복·불필요 인덱스)',useCache:'스캔 캐시 사용 (안 바뀐 DB는 다시 안 읽음)',integrity:'무결성 검사',integrityOff:'끄기',integrityQuick:'빠른 검사 (quick_check)',integrityFull:'전체 검사 (+ 외래키)',workers:'병렬 작업 수',workersAuto:'자동',clearCache:'스캔 캐시 지우기',
    tabCandidates:'정리 후보',tabDbs:'DB 목록',tabTables:'테이블',tabDuplicates:'중복 파일',tabSchema:'스키마 비교',tabIndexes:'인덱스',tabSnapshot:'스냅샷',tabSql:'정리 SQL',tabReport:'보고서',searchPh:'테이블 / DB 이름 검색',ready:'폴더를 추가하고 “DB 분석”을 누르세요. 아무것도 바꾸거나 지우지 않습니다.',saveReport:'보고서 저장 (.md)',working:'분석 중 (읽기 전용)…',
    copySql:'SQL 복사',saveSql:'SQL 저장 (.sql)',saveSnapshot:'스냅샷 저장',compareSnapshot:'이 파일과 비교',
    needPath:'폴더나 DB 파일을 먼저 하나 이상 추가하세요.',scanning:'분석 중…',done:(n,s)=>`완료: DB ${n}개, 합계 ${s}. 미리보기만 했고 아무것도 바꾸지 않았습니다.`,failed:'실패: ',saved:'저장됨: ',noData:'아직 결과가 없습니다. 먼저 분석하세요.',estSaving:'절약 추정 (최대치)',confidence:'신뢰도',high:'높음',medium:'중간',low:'낮음',dbCount:'DB 개수',totalSize:'전체 크기',tableCount:'테이블',candidateCount:'정리 후보',estTotal:'절약 추정 합계 (최대치, 겹침 중복 계산됨)',
    cacheInfo:(h,m,w,ms)=>`캐시 사용 ${h}개 / 다시 읽음 ${m}개 · 병렬 ${w}개 · ${(ms/1000).toFixed(1)}초`,cacheCleared:'스캔 캐시를 지웠습니다 (이 프로그램 캐시 파일만).',copied:'정리 SQL을 복사했습니다. 이 프로그램은 실행하지 않습니다.',
    dupNone:'똑같은 파일이 없습니다 (같은 크기 파일만 해시했습니다).',dupWasted:'하나만 남기면 절약',hashFull:'전체 SHA-256',hashSampled:'샘플 해시 (큰 파일 일부 블록)',
    schemaSame:'스키마 같음',schemaDiff:'스키마 다름',schemaNone:'DB끼리 겹치는 테이블 이름이 없습니다.',
    indexNone:'인덱스 문제가 없습니다.',snapshotHint:'지금 스캔을 스냅샷 파일로 저장해 두고, 나중에 새 스캔과 그 파일을 비교합니다. 지정한 스냅샷 파일만 쓰고 읽습니다.',
    snapshotNone:'아직 비교 결과가 없습니다. 스냅샷을 저장하고, 나중에 다시 스캔한 뒤 “이 파일과 비교”를 누르세요.',
    sqlHint:'직접 검토하라고 생성만 한 것입니다. 모든 문장이 주석 처리돼 있고, 이 프로그램은 실행하지 않습니다.',
    addedDbs:'추가된 DB',removedDbs:'사라진 DB',changedDbs:'바뀐 DB',unchangedDbs:'안 바뀐 DB',schemaChanged:'스키마 바뀜',tablesAdded:'추가된 테이블',tablesRemoved:'사라진 테이블',fromCache:'캐시',integrityCol:'무결성',hashCol:'해시'}
};
let lang = localStorage.getItem('omadbclean-lang') || 'en';
let paths = JSON.parse(localStorage.getItem('omadbclean-paths') || '[]');
let report = null;
let snapshotDiff = null;
let activeTab = 'candidates';
const $ = id => document.getElementById(id);
const t = () => I18N[lang];
const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
function toast(msg) {
  let el = document.getElementById('appToast');
  if (!el) { el = document.createElement('div'); el.id = 'appToast'; document.body.appendChild(el); }
  el.textContent = msg; el.hidden = false;
  clearTimeout(toast._h); toast._h = setTimeout(() => { el.hidden = true; }, 4200);
}

// --- common progress status window: task name, current item, real % or indeterminate ---
function progEnsure() {
  if (document.getElementById("progOverlay")) return;
  const d = document.createElement("div");
  d.id = "progOverlay"; d.hidden = true;
  d.innerHTML = '<div class="prog-card" role="status" aria-live="polite">' +
    '<div class="prog-title" id="progTitle"></div>' +
    '<div class="prog-item" id="progItem"></div>' +
    '<div class="prog-track"><div class="prog-fill indet" id="progFill"></div></div>' +
    '<div class="prog-meta"><span id="progPct"></span><span id="progCount"></span></div></div>';
  document.body.appendChild(d);
}
function progShow(title, item, total) {
  progEnsure();
  document.getElementById("progTitle").textContent = title || "";
  const it = document.getElementById("progItem");
  it.textContent = item || ""; it.title = item || "";
  const fill = document.getElementById("progFill");
  fill.className = "prog-fill indet"; fill.style.width = "";
  document.getElementById("progPct").textContent = "";
  document.getElementById("progCount").textContent = total ? `0 / ${total}` : "";
  document.getElementById("progOverlay").hidden = false;
}
function progUpdate(done, total, item) {
  progEnsure();
  if (item !== undefined) {
    const it = document.getElementById("progItem");
    it.textContent = item || ""; it.title = item || "";
  }
  const fill = document.getElementById("progFill");
  if (total > 0) {
    const pct = Math.min(100, Math.round(done * 100 / total));
    fill.className = "prog-fill"; fill.style.width = pct + "%";
    document.getElementById("progPct").textContent = pct + "%";
    document.getElementById("progCount").textContent = `${done} / ${total}`;
  } else {
    fill.className = "prog-fill indet"; fill.style.width = "";
    document.getElementById("progPct").textContent = "";
    document.getElementById("progCount").textContent = "";
  }
}
function progHide() {
  const d = document.getElementById("progOverlay");
  if (d) d.hidden = true;
}


function fmtBytes(n) {
  if (n === null || n === undefined) return '?';
  const u = ['B','KB','MB','GB','TB']; let v = Number(n), i = 0;
  while (Math.abs(v) >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(i ? 1 : 0)} ${u[i]}`;
}
function fmtNum(n) { return n === null || n === undefined ? '?' : Number(n).toLocaleString(); }
function esc(s) { return String(s ?? '').replace(/[&<>\"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c])); }
function shortHash(h) { return h ? h.slice(0, 12) + '…' : ''; }

function applyLang() {
  document.documentElement.lang = lang;
  document.querySelectorAll('[data-i18n]').forEach(el => { const v = t()[el.dataset.i18n]; if (typeof v === 'string') el.textContent = v; });
  document.querySelectorAll('[data-i18n-ph]').forEach(el => { el.placeholder = t()[el.dataset.i18nPh] || ''; });
  $('langSel').value = lang;
  renderPaths(); renderSummary(); renderTab();
}
function renderPaths() {
  $('pathList').innerHTML = paths.map((p, i) =>
    `<li><span class="mono">${esc(p)}</span><button data-del="${i}" title="Remove">✕</button></li>`).join('');
  $('pathList').querySelectorAll('[data-del]').forEach(b => b.onclick = () => {
    paths.splice(Number(b.dataset.del), 1); savePaths(); renderPaths();
  });
}
function savePaths() { localStorage.setItem('omadbclean-paths', JSON.stringify(paths)); }
function addPath(p) {
  p = (p || '').trim(); if (!p || paths.includes(p)) return;
  paths.push(p); savePaths(); renderPaths();
}

function renderSummary() {
  if (!report) { $('summary').innerHTML = ''; return; }
  const est = report.candidates.reduce((a, c) => a + Math.max(0, c.est_saving_bytes || 0), 0);
  $('summary').innerHTML =
    `${t().dbCount}: <b>${report.dbs.length}</b><br>${t().totalSize}: <b>${fmtBytes(report.total_bytes)}</b><br>` +
    `${t().tableCount}: <b>${fmtNum(report.total_tables)}</b><br>${t().candidateCount}: <b>${report.candidates.length}</b><br>` +
    `${t().estTotal}: <b>${fmtBytes(est)}</b><br>` +
    `<span class="hint">${esc(t().cacheInfo(report.cache_hits || 0, report.cache_misses || 0, report.workers_used || 1, report.elapsed_ms || 0))}</span>`;
}

function filteredDbs() {
  const q = $('searchInput').value.trim().toLowerCase();
  if (!q) return report.dbs;
  return report.dbs.filter(d => d.path.toLowerCase().includes(q) || d.tables.some(x => x.name.toLowerCase().includes(q)));
}

function renderTab() {
  document.querySelectorAll('.tab').forEach(b => b.classList.toggle('active', b.dataset.tab === activeTab));
  $('reportBar').classList.toggle('hidden', activeTab !== 'report' || !report);
  $('sqlBar').classList.toggle('hidden', activeTab !== 'sql' || !report);
  $('snapshotBar').classList.toggle('hidden', activeTab !== 'snapshot' || !report);
  const body = $('tabBody');
  if (!report) { body.innerHTML = `<p class="hint">${t().noData}</p>`; return; }
  const q = $('searchInput').value.trim().toLowerCase();
  if (activeTab === 'candidates') {
    const list = report.candidates.filter(c => !q || (c.title + c.items.join(' ')).toLowerCase().includes(q));
    body.innerHTML = list.map(c => `<div class="card">
      <h4>${esc(c.title)}</h4>
      <div><span class="pill ${esc(c.confidence)}">${t().confidence}: ${esc(t()[c.confidence] || c.confidence)}</span>
      <span class="save">${t().estSaving}: ${fmtBytes(c.est_saving_bytes)}</span></div>
      <p class="detail">${esc(c.detail)}</p>
      <ul>${c.items.map(i => `<li class="mono">${esc(i)}</li>`).join('')}</ul></div>`).join('')
      || `<p class="hint">-</p>`;
  } else if (activeTab === 'dbs') {
    body.innerHTML = `<table><thead><tr><th>DB</th><th class="num">Size</th><th class="num">WAL</th><th class="num">Tables</th><th>Journal</th><th class="num">Free pages</th><th>${t().integrityCol}</th><th>${t().hashCol}</th></tr></thead><tbody>${
      filteredDbs().map(d => `<tr><td class="mono">${esc(d.path)}${d.from_cache ? ` <span class="pill">${t().fromCache}</span>` : ''}${d.error ? `<br><span class="save">${esc(d.error)}</span>` : ''}</td>
        <td class="num">${fmtBytes(d.bytes)}</td><td class="num">${fmtBytes(d.wal_bytes)}</td>
        <td class="num">${d.tables.length}</td><td>${esc(d.journal_mode)}</td><td class="num">${fmtNum(d.freelist_pages)}</td>
        <td>${esc(d.integrity || '')}${d.fk_violations ? `<br>FK: ${d.fk_violations}` : ''}${(d.integrity_messages || []).length ? `<br><span class="hint">${esc(d.integrity_messages.slice(0, 3).join(' / '))}</span>` : ''}</td>
        <td class="mono" title="${esc(d.sha256 || '')}">${esc(shortHash(d.sha256))}${d.hash_kind ? `<br><span class="hint">${esc(d.hash_kind)}</span>` : ''}<br><span class="hint">schema ${esc(shortHash(d.schema_hash))}</span></td></tr>`).join('')
    }</tbody></table>`;
  } else if (activeTab === 'tables') {
    const rows = [];
    for (const d of filteredDbs()) for (const tb of d.tables) {
      if (q && !tb.name.toLowerCase().includes(q) && !d.path.toLowerCase().includes(q)) continue;
      rows.push({d, tb});
    }
    rows.sort((a, b) => (b.tb.bytes || 0) - (a.tb.bytes || 0));
    body.innerHTML = `<table><thead><tr><th>Table</th><th>DB</th><th class="num">Rows</th><th class="num">Size</th><th>Date range</th><th>Columns</th></tr></thead><tbody>${
      rows.slice(0, 1000).map(({d, tb}) => `<tr><td>${esc(tb.name)}</td><td class="mono">${esc(d.name)}</td>
        <td class="num">${fmtNum(tb.rows)}</td><td class="num">${fmtBytes(tb.bytes)}</td>
        <td>${tb.date_col ? `${esc(tb.date_col)}: ${esc(tb.date_min)} ~ ${esc(tb.date_max)}` : ''}</td>
        <td class="mono">${esc(tb.columns.join(', '))}</td></tr>`).join('')
    }</tbody></table>`;
  } else if (activeTab === 'duplicates') {
    const groups = (report.duplicate_groups || []).filter(g => !q || g.paths.join(' ').toLowerCase().includes(q));
    body.innerHTML = groups.map(g => `<div class="card">
      <h4>${g.paths.length} × ${fmtBytes(g.bytes_each)} — ${esc(g.hash_kind === 'full' ? t().hashFull : t().hashSampled)}</h4>
      <div><span class="save">${t().dupWasted}: ${fmtBytes(g.wasted_bytes)}</span></div>
      <p class="detail mono">${esc(g.hash)}</p>
      <ul>${g.paths.map(p => `<li class="mono">${esc(p)}</li>`).join('')}</ul></div>`).join('')
      || `<p class="hint">${t().dupNone}</p>`;
  } else if (activeTab === 'schema') {
    const list = (report.schema_comparisons || []).filter(c => !q || c.table.includes(q));
    body.innerHTML = list.map(c => `<div class="card">
      <h4>${esc(c.table)} — <span class="${c.identical ? '' : 'save'}">${c.identical ? t().schemaSame : t().schemaDiff}</span></h4>
      ${c.differences.map(d => `<p class="detail">${esc(d)}</p>`).join('')}
      ${c.variants.map(v => `<p class="detail mono">${esc(v.columns_desc)}</p>
        <ul>${v.dbs.map(p => `<li class="mono">${esc(p)}</li>`).join('')}</ul>`).join('')}
      </div>`).join('')
      || `<p class="hint">${t().schemaNone}</p>`;
  } else if (activeTab === 'indexes') {
    const findings = (report.index_findings || []).filter(f => !q || (f.db_path + f.table + f.index).toLowerCase().includes(q));
    const all = [];
    for (const d of filteredDbs()) for (const ix of (d.indexes || [])) {
      if (q && !ix.name.toLowerCase().includes(q) && !ix.table.toLowerCase().includes(q) && !d.path.toLowerCase().includes(q)) continue;
      all.push({d, ix});
    }
    all.sort((a, b) => (b.ix.bytes || 0) - (a.ix.bytes || 0));
    body.innerHTML =
      (findings.map(f => `<div class="card"><h4>${esc(f.kind)}: ${esc(f.index || f.table)}</h4>
        <div><span class="save">${fmtBytes(f.bytes)}</span></div>
        <p class="detail">${esc(f.detail)}</p>
        <ul><li class="mono">${esc(f.db_path)} :: ${esc(f.table)}</li></ul></div>`).join('')
        || `<p class="hint">${t().indexNone}</p>`) +
      `<table><thead><tr><th>Index</th><th>Table</th><th>DB</th><th>Columns</th><th class="num">Size</th><th>Unique</th></tr></thead><tbody>${
        all.slice(0, 1000).map(({d, ix}) => `<tr><td>${esc(ix.name)}</td><td>${esc(ix.table)}</td>
          <td class="mono">${esc(d.name)}</td><td class="mono">${esc(ix.columns.join(', '))}${ix.partial ? ' (partial)' : ''}</td>
          <td class="num">${fmtBytes(ix.bytes)}</td><td>${ix.unique ? 'yes' : ''}</td></tr>`).join('')
      }</tbody></table>`;
  } else if (activeTab === 'snapshot') {
    let html = `<p class="hint">${t().snapshotHint}</p>`;
    if (!snapshotDiff) {
      html += `<p class="hint">${t().snapshotNone}</p>`;
    } else {
      const d = snapshotDiff;
      html += `<div class="card"><h4>${new Date(d.old_generated_unix * 1000).toLocaleString()} → ${new Date(d.new_generated_unix * 1000).toLocaleString()}</h4>
        <p class="detail">${t().addedDbs}: ${d.added_dbs.length} · ${t().removedDbs}: ${d.removed_dbs.length} · ${t().changedDbs}: ${d.changed_dbs.length} · ${t().unchangedDbs}: ${d.unchanged_dbs}</p>
        ${d.added_dbs.map(p => `<p class="detail mono">+ ${esc(p)}</p>`).join('')}
        ${d.removed_dbs.map(p => `<p class="detail mono">- ${esc(p)}</p>`).join('')}
        </div>` +
        d.changed_dbs.map(c => `<div class="card"><h4 class="mono">${esc(c.path)}</h4>
          <p class="detail">${c.bytes_delta >= 0 ? '+' : ''}${fmtBytes(c.bytes_delta)}${c.schema_changed ? ` · ${t().schemaChanged}` : ''}</p>
          ${c.tables_added.length ? `<p class="detail">${t().tablesAdded}: ${esc(c.tables_added.join(', '))}</p>` : ''}
          ${c.tables_removed.length ? `<p class="detail">${t().tablesRemoved}: ${esc(c.tables_removed.join(', '))}</p>` : ''}
          ${c.row_changes.map(r => `<p class="detail mono">${esc(r)}</p>`).join('')}
          </div>`).join('');
    }
    body.innerHTML = html;
  } else if (activeTab === 'sql') {
    body.innerHTML = `<p class="hint">${t().sqlHint}</p><pre class="report">${esc(report.cleanup_sql || '')}</pre>`;
  } else {
    body.innerHTML = `<pre class="report">${esc(buildMarkdown())}</pre>`;
  }
}

function buildMarkdown() {
  if (!report) return '';
  const lines = [];
  lines.push('# OMA-DBClean report (read-only preview)');
  lines.push('');
  lines.push(`- Generated: ${new Date(report.generated_unix * 1000).toISOString()}`);
  lines.push(`- Databases: ${report.dbs.length}, total ${fmtBytes(report.total_bytes)}, tables ${report.total_tables}`);
  lines.push(`- Workers: ${report.workers_used || 1}, cache hits: ${report.cache_hits || 0}, re-read: ${report.cache_misses || 0}, elapsed: ${((report.elapsed_ms || 0) / 1000).toFixed(1)}s`);
  lines.push('- Nothing was deleted, moved, or modified. Estimates are upper bounds; overlaps may double-count.');
  if (report.warnings.length) { lines.push('', '## Warnings'); report.warnings.forEach(w => lines.push(`- ${w}`)); }
  lines.push('', '## Cleanup candidates');
  for (const c of report.candidates) {
    lines.push('', `### ${c.title}`,
      `- kind: ${c.kind}, confidence: ${c.confidence}, est. saving (upper bound): ${fmtBytes(c.est_saving_bytes)}`,
      `- ${c.detail}`);
    c.items.forEach(i => lines.push(`  - ${i}`));
  }
  lines.push('', '## Duplicate files (content hash)');
  if (!(report.duplicate_groups || []).length) lines.push('', '- none found');
  for (const g of report.duplicate_groups || []) {
    lines.push('', `### ${g.paths.length} x ${fmtBytes(g.bytes_each)} (${g.hash_kind} hash)`,
      `- sha256: ${g.hash}`, `- wasted if one copy is kept: ${fmtBytes(g.wasted_bytes)}`);
    g.paths.forEach(p => lines.push(`  - ${p}`));
  }
  lines.push('', '## Schema comparison (same table across databases)');
  if (!(report.schema_comparisons || []).length) lines.push('', '- no shared table names');
  for (const c of report.schema_comparisons || []) {
    lines.push('', `### ${c.table} — ${c.identical ? 'identical' : 'DIFFERS'}`);
    c.differences.forEach(d => lines.push(`- ${d}`));
    for (const v of c.variants) {
      lines.push(`- columns: ${v.columns_desc}`);
      v.dbs.forEach(p => lines.push(`  - ${p}`));
    }
  }
  lines.push('', '## Index findings');
  if (!(report.index_findings || []).length) lines.push('', '- none');
  for (const f of report.index_findings || []) {
    lines.push(`- [${f.kind}] ${f.db_path} :: ${f.table} :: ${f.index} (${fmtBytes(f.bytes)}) — ${f.detail}`);
  }
  lines.push('', '## Integrity');
  for (const d of report.dbs) {
    lines.push(`- ${d.path}: ${d.integrity || '?'}${d.fk_violations ? `, FK violations ${d.fk_violations}` : ''}${(d.integrity_messages || []).length ? ` — ${d.integrity_messages.join(' / ')}` : ''}`);
  }
  if (snapshotDiff) {
    const d = snapshotDiff;
    lines.push('', '## Snapshot comparison',
      `- ${new Date(d.old_generated_unix * 1000).toISOString()} -> ${new Date(d.new_generated_unix * 1000).toISOString()}`,
      `- added: ${d.added_dbs.length}, removed: ${d.removed_dbs.length}, changed: ${d.changed_dbs.length}, unchanged: ${d.unchanged_dbs}`);
    d.added_dbs.forEach(p => lines.push(`  - added ${p}`));
    d.removed_dbs.forEach(p => lines.push(`  - removed ${p}`));
    for (const c of d.changed_dbs) {
      lines.push(`  - changed ${c.path} (${c.bytes_delta >= 0 ? '+' : ''}${fmtBytes(c.bytes_delta)}${c.schema_changed ? ', schema changed' : ''})`);
      c.tables_added.forEach(x => lines.push(`    - table added ${x}`));
      c.tables_removed.forEach(x => lines.push(`    - table removed ${x}`));
      c.row_changes.forEach(x => lines.push(`    - ${x}`));
    }
  }
  lines.push('', '## Databases');
  for (const d of report.dbs) {
    lines.push('', `### ${d.path}`,
      `- size ${fmtBytes(d.bytes)}, WAL ${fmtBytes(d.wal_bytes)}, journal ${d.journal_mode}, free pages ${d.freelist_pages}, integrity ${d.integrity || '?'}${d.from_cache ? ', from cache' : ''}${d.error ? `, ERROR: ${d.error}` : ''}`,
      `- schema hash ${d.schema_hash || ''}${d.sha256 ? `, file hash (${d.hash_kind}) ${d.sha256}` : ''}`,
      '', '| table | rows | size | date range | columns |', '|---|---:|---:|---|---|');
    for (const tb of d.tables) {
      lines.push(`| ${tb.name} | ${fmtNum(tb.rows)} | ${fmtBytes(tb.bytes)} | ${tb.date_col ? `${tb.date_col}: ${tb.date_min} ~ ${tb.date_max}` : ''} | ${tb.columns.join(', ')} |`);
    }
    if ((d.indexes || []).length) {
      lines.push('', '| index | table | columns | size | unique |', '|---|---|---|---:|---|');
      for (const ix of d.indexes) {
        lines.push(`| ${ix.name} | ${ix.table} | ${ix.columns.join(', ')} | ${fmtBytes(ix.bytes)} | ${ix.unique ? 'yes' : ''} |`);
      }
    }
  }
  lines.push('', '## Cleanup SQL (generated only, never executed by this program)', '', '```sql',
    (report.cleanup_sql || '').trimEnd(), '```');
  lines.push('', '## Suggested order',
    '1. Decide which copy each program actually opens (duplicate-file / same-name / table-overlap, high confidence first).',
    '2. Stop collecting the same data in two places; keep one collector and let others read that DB.',
    '3. Back up, then remove or archive the extra copy by hand. This program never deletes.');
  return lines.join('\n');
}

async function runScan() {
  if (!paths.length) { $('statusBar').textContent = t().needPath; return; }
  $('progressPopup').classList.remove('hidden');
  $('progressBar').className = 'bar-fill indet';
  $('progressBar').style.width = '';
  $('progressPct').textContent = '';
  $('progressCount').textContent = '';
  $('progressText').textContent = t().scanning + ' ' + paths.join(', ');
  try {
    report = await invoke('scan_dbs', {
      paths, recursive: $('optRecursive').checked,
      countRows: $('optRows').checked, dateRange: $('optDates').checked,
      workers: Number($('optWorkers').value),
      useCache: $('optCache').checked,
      hashDuplicates: $('optHash').checked,
      integrity: $('optIntegrity').value,
      indexAnalysis: $('optIndex').checked
    });
    snapshotDiff = null;
    $('statusBar').textContent = t().done(report.dbs.length, fmtBytes(report.total_bytes));
    toast(t().done(report.dbs.length, fmtBytes(report.total_bytes)));
    $('footInfo').textContent = report.warnings.join(' · ');
  } catch (e) {
    $('statusBar').textContent = t().failed + e;
    toast(t().failed + e);
  } finally {
    $('progressPopup').classList.add('hidden');
    renderSummary(); renderTab();
  }
}

async function saveText(pathInputId, content, title) {
  progShow(title, $(pathInputId).value);
  try {
    const saved = await invoke('save_text_file', {path: $(pathInputId).value, content});
    $('statusBar').textContent = t().saved + saved;
    toast(t().saved + saved);
  } catch (e) { $('statusBar').textContent = t().failed + e; toast(t().failed + e); }
  finally { progHide(); }
}

function init() {
  const themeSel = $('themeSel');
  themeSel.innerHTML = THEMES.map(([v, n]) => `<option value="${v}">${n}</option>`).join('');
  const theme = localStorage.getItem('omadbclean-theme') || 'caramel';
  document.documentElement.dataset.theme = theme; themeSel.value = theme;
  themeSel.onchange = () => { document.documentElement.dataset.theme = themeSel.value; localStorage.setItem('omadbclean-theme', themeSel.value); };
  $('langSel').onchange = () => { lang = $('langSel').value; localStorage.setItem('omadbclean-lang', lang); applyLang(); };
  $('addBtn').onclick = () => { addPath($('pathInput').value); $('pathInput').value = ''; };
  $('pathInput').addEventListener('keydown', e => { if (e.key === 'Enter') $('addBtn').click(); });
  document.querySelectorAll('.preset').forEach(b => b.onclick = () => addPath(b.dataset.path));
  $('scanBtn').onclick = runScan;
  const cancel = () => invoke('cancel_scan').catch(() => {});
  $('cancelBtn').onclick = cancel;
  $('progressCancel').onclick = cancel;
  $('clearCacheBtn').onclick = async () => {
    try { await invoke('clear_scan_cache'); toast(t().cacheCleared); $('statusBar').textContent = t().cacheCleared; }
    catch (e) { toast(t().failed + e); }
  };
  document.querySelectorAll('.tab').forEach(b => b.onclick = () => { activeTab = b.dataset.tab; renderTab(); });
  $('searchInput').addEventListener('input', renderTab);
  $('saveReportBtn').onclick = () => saveText('reportPath', buildMarkdown(), t().saveReport);
  $('saveSqlBtn').onclick = () => report && saveText('sqlPath', report.cleanup_sql || '', t().saveSql);
  $('copySqlBtn').onclick = async () => {
    if (!report) return;
    try { await navigator.clipboard.writeText(report.cleanup_sql || ''); toast(t().copied); }
    catch (e) { toast(t().failed + e); }
  };
  $('saveSnapshotBtn').onclick = () => report &&
    saveText('snapshotPath', JSON.stringify(report.snapshot, null, 2), t().saveSnapshot);
  $('compareSnapshotBtn').onclick = async () => {
    if (!report) return;
    progShow(t().compareSnapshot, $('snapshotPath').value);
    try {
      const oldJson = await invoke('load_text_file', {path: $('snapshotPath').value});
      snapshotDiff = await invoke('compare_snapshot', {oldJson, newSnapshot: report.snapshot});
      renderTab();
      toast(t().tabSnapshot + ': ' + snapshotDiff.changed_dbs.length);
    } catch (e) { $('statusBar').textContent = t().failed + e; toast(t().failed + e); }
    finally { progHide(); }
  };
  document.addEventListener('dragover', e => { e.preventDefault(); document.body.classList.add('dragover'); });
  document.addEventListener('dragleave', () => document.body.classList.remove('dragover'));
  document.addEventListener('drop', e => { e.preventDefault(); document.body.classList.remove('dragover'); });
  if (window.__TAURI__ && window.__TAURI__.event) {
    window.__TAURI__.event.listen('scan-progress', ev => {
      const p = ev.payload;
      if (p.total > 0) {
        const pct = Math.min(100, Math.round(p.current / p.total * 100));
        $('progressBar').className = 'bar-fill';
        $('progressBar').style.width = pct + '%';
        $('progressPct').textContent = pct + '%';
        $('progressCount').textContent = `${p.current} / ${p.total}`;
      } else {
        $('progressBar').className = 'bar-fill indet';
        $('progressBar').style.width = '';
        $('progressPct').textContent = '';
        $('progressCount').textContent = '';
      }
      $('progressText').textContent = (p.phase ? p.phase + ': ' : '') + (p.message || '');
    });
    window.__TAURI__.event.listen('tauri://drag-drop', ev => {
      (ev.payload.paths || []).forEach(addPath);
    }).catch(() => {});
  }
  applyLang();
}
document.addEventListener('DOMContentLoaded', init);
