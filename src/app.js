'use strict';
const THEMES = [['caramel','Cafe Caramel'],['black','Black'],['dark-green','Dark Green'],['navy','Navy'],['dark-gray','Dark Gray'],['light-gray','Light Gray'],['slate','Slate Blue'],['beige-pink','Beige Pink'],['lavender','Lavender'],['clean-white','Clean White']];
const I18N = {
  en: {scan:'▶ Analyze databases',cancel:'Cancel',readOnly:'READ-ONLY · preview only, nothing is deleted',folders:'Folders / DB files to scan',add:'Add',dropHint:'Drag & drop folders or .db files here, or type a path.',presets:'Quick add',options:'Options',recursive:'Include subfolders',countRows:'Count rows per table (slower on huge DBs)',dateRange:'Date column min/max',tabCandidates:'Cleanup candidates',tabDbs:'Databases',tabTables:'Tables',tabReport:'Report',searchPh:'Search table / DB name',ready:'Add folders, then press “Analyze databases”. Nothing is changed or deleted.',saveReport:'Save report (.md)',working:'Analyzing (read-only)…',
    needPath:'Add at least one folder or DB file first.',scanning:'Analyzing…',done:(n,s)=>`Done: ${n} databases, ${s} total. Preview only — nothing was changed.`,failed:'Failed: ',saved:'Report saved: ',noData:'No result yet. Run the analysis first.',estSaving:'est. saving (upper bound)',confidence:'confidence',high:'high',medium:'medium',low:'low',dbCount:'databases',totalSize:'total size',tableCount:'tables',candidateCount:'candidates',estTotal:'est. saving total (upper bound, overlaps double-counted)'},
  ko: {scan:'▶ DB 분석',cancel:'취소',readOnly:'읽기 전용 · 미리보기만, 아무것도 지우지 않음',folders:'스캔할 폴더 / DB 파일',add:'추가',dropHint:'폴더나 .db 파일을 끌어다 놓거나 경로를 입력하세요.',presets:'빠른 추가',options:'옵션',recursive:'하위 폴더 포함',countRows:'테이블별 행수 세기 (큰 DB는 느림)',dateRange:'날짜 칸 최소/최대',tabCandidates:'정리 후보',tabDbs:'DB 목록',tabTables:'테이블',tabReport:'보고서',searchPh:'테이블 / DB 이름 검색',ready:'폴더를 추가하고 “DB 분석”을 누르세요. 아무것도 바꾸거나 지우지 않습니다.',saveReport:'보고서 저장 (.md)',working:'분석 중 (읽기 전용)…',
    needPath:'폴더나 DB 파일을 먼저 하나 이상 추가하세요.',scanning:'분석 중…',done:(n,s)=>`완료: DB ${n}개, 합계 ${s}. 미리보기만 했고 아무것도 바꾸지 않았습니다.`,failed:'실패: ',saved:'보고서 저장됨: ',noData:'아직 결과가 없습니다. 먼저 분석하세요.',estSaving:'절약 추정 (최대치)',confidence:'신뢰도',high:'높음',medium:'중간',low:'낮음',dbCount:'DB 개수',totalSize:'전체 크기',tableCount:'테이블',candidateCount:'정리 후보',estTotal:'절약 추정 합계 (최대치, 겹침 중복 계산됨)'}
};
let lang = localStorage.getItem('omadbclean-lang') || 'en';
let paths = JSON.parse(localStorage.getItem('omadbclean-paths') || '[]');
let report = null;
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
function esc(s) { return String(s ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c])); }

function applyLang() {
  document.documentElement.lang = lang;
  document.querySelectorAll('[data-i18n]').forEach(el => { const v = t()[el.dataset.i18n]; if (typeof v === 'string') el.textContent = v; });
  document.querySelectorAll('[data-i18n-ph]').forEach(el => { el.placeholder = t()[el.dataset.i18nPh] || ''; });
  $('langSel').value = lang;
  renderPaths(); renderTab();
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
    `${t().estTotal}: <b>${fmtBytes(est)}</b>`;
}

function filteredDbs() {
  const q = $('searchInput').value.trim().toLowerCase();
  if (!q) return report.dbs;
  return report.dbs.filter(d => d.path.toLowerCase().includes(q) || d.tables.some(x => x.name.toLowerCase().includes(q)));
}

function renderTab() {
  document.querySelectorAll('.tab').forEach(b => b.classList.toggle('active', b.dataset.tab === activeTab));
  $('reportBar').classList.toggle('hidden', activeTab !== 'report' || !report);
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
    body.innerHTML = `<table><thead><tr><th>DB</th><th class="num">Size</th><th class="num">WAL</th><th class="num">Tables</th><th>Journal</th><th class="num">Free pages</th></tr></thead><tbody>${
      filteredDbs().map(d => `<tr><td class="mono">${esc(d.path)}${d.error ? `<br><span class="save">${esc(d.error)}</span>` : ''}</td>
        <td class="num">${fmtBytes(d.bytes)}</td><td class="num">${fmtBytes(d.wal_bytes)}</td>
        <td class="num">${d.tables.length}</td><td>${esc(d.journal_mode)}</td><td class="num">${fmtNum(d.freelist_pages)}</td></tr>`).join('')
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
  lines.push('- Nothing was deleted, moved, or modified. Estimates are upper bounds; overlaps may double-count.');
  if (report.warnings.length) { lines.push('', '## Warnings'); report.warnings.forEach(w => lines.push(`- ${w}`)); }
  lines.push('', '## Cleanup candidates');
  for (const c of report.candidates) {
    lines.push('', `### ${c.title}`,
      `- kind: ${c.kind}, confidence: ${c.confidence}, est. saving (upper bound): ${fmtBytes(c.est_saving_bytes)}`,
      `- ${c.detail}`);
    c.items.forEach(i => lines.push(`  - ${i}`));
  }
  lines.push('', '## Databases');
  for (const d of report.dbs) {
    lines.push('', `### ${d.path}`,
      `- size ${fmtBytes(d.bytes)}, WAL ${fmtBytes(d.wal_bytes)}, journal ${d.journal_mode}, free pages ${d.freelist_pages}${d.error ? `, ERROR: ${d.error}` : ''}`,
      '', '| table | rows | size | date range | columns |', '|---|---:|---:|---|---|');
    for (const tb of d.tables) {
      lines.push(`| ${tb.name} | ${fmtNum(tb.rows)} | ${fmtBytes(tb.bytes)} | ${tb.date_col ? `${tb.date_col}: ${tb.date_min} ~ ${tb.date_max}` : ''} | ${tb.columns.join(', ')} |`);
    }
  }
  lines.push('', '## Suggested order',
    '1. Decide which copy each program actually opens (same-name / table-overlap, high confidence first).',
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
      countRows: $('optRows').checked, dateRange: $('optDates').checked
    });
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
  document.querySelectorAll('.tab').forEach(b => b.onclick = () => { activeTab = b.dataset.tab; renderTab(); });
  $('searchInput').addEventListener('input', renderTab);
  $('saveReportBtn').onclick = async () => {
    progShow(t().saveReport, $('reportPath').value);
    try {
      const saved = await invoke('save_report', {path: $('reportPath').value, content: buildMarkdown()});
      $('statusBar').textContent = t().saved + saved;
      toast(t().saved + saved);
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
      $('progressText').textContent = p.message || '';
    });
    window.__TAURI__.event.listen('tauri://drag-drop', ev => {
      (ev.payload.paths || []).forEach(addPath);
    }).catch(() => {});
  }
  applyLang();
}
document.addEventListener('DOMContentLoaded', init);
