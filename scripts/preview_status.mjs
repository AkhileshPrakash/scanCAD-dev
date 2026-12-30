import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

// Minimal zero-dependency read-only status viewer for the AI Studio Node.js container.
// NOT part of the native Rust scanCAD by Nexvora desktop product or installers.

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const PORT = Number(process.env.PORT || 3000);
const HOST = '0.0.0.0';

const ALLOWED_DOCS = [
  'STATUS.md',
  'DEADLINE_STATUS.md',
  'MODULE_STATUS.md',
  'NEXT_ACTION.md',
  'LOCAL_BUILD_AUDIT_REPORT.md',
  'BUILD_STATUS.md',
  'TEAM_ROLES.md',
  'WORK_LOG.md',
  'INTEGRATION_REPORT.md',
  'TASKS.md',
  'BUGS.md',
  'HANDOFF.md',
  'DECISIONS.md',
  'MASTER_PLAN.md',
  'RELEASE_GATE.md',
  'CHANGELOG.md',
  'QUESTIONS.md',
];

function escapeHtml(text) {
  return String(text)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

function readDocSafe(name) {
  if (!ALLOWED_DOCS.includes(name)) return null;
  const target = path.join(ROOT, name);
  try {
    return fs.readFileSync(target, 'utf8');
  } catch {
    return null;
  }
}

const ALLOWED_DOWNLOADS = [
  { name: 'scanCAD-Final-Audited-Source.zip', label: 'FINAL Audited Source Archive (.zip — Desktop + Android + JNI + Rust crates + all red-team fixes & regression tests)', mime: 'application/zip' },
  { name: 'scanCAD-Final-Audited-Source.zip.sha256', label: 'FINAL Audited Source SHA-256', mime: 'text/plain; charset=utf-8' },
  { name: 'scanCAD-Red-Team-Security-Lab.zip', label: 'Red-Team Security Lab (.zip — executable security harness, fuzzers, red_team_penetration.rs, security reports)', mime: 'application/zip' },
  { name: 'scanCAD-Complete-Automated-Test-Suite.zip', label: 'Complete Automated Test Suite (.zip — Rust, Android, red-team, fuzz, stress, metrology, DXF tests)', mime: 'application/zip' },
  { name: 'scanCAD-Cross-Platform-Testing-Kit.zip', label: 'Cross-Platform Testing Kit (.zip — Ubuntu X11/Wayland, Windows 10/11, Android API 28+/ARM64/ARMv7 scripts & matrix)', mime: 'application/zip' },
  { name: 'scanCAD-Final-QA-Handover.zip', label: 'Final QA Handover Bundle (.zip — all 13 reports + prompts + bug tracker + release gate + PROJECT_HANDOVER)', mime: 'application/zip' },
  { name: 'RED_TEAM_REPORT.md', label: 'Red-Team Summary Report (RED_TEAM_REPORT.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'PENETRATION_TEST_RESULTS.json', label: 'Penetration Test Results (PENETRATION_TEST_RESULTS.json)', mime: 'application/json; charset=utf-8' },
  { name: 'SOURCE_AUDIT_COVERAGE.json', label: 'File & Function Audit Coverage (SOURCE_AUDIT_COVERAGE.json)', mime: 'application/json; charset=utf-8' },
  { name: 'FUZZ_TEST_REPORT.md', label: 'Fuzz Test Report (FUZZ_TEST_REPORT.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'BUG_HUNT_REPORT.md', label: 'Bug Hunt Report (BUG_HUNT_REPORT.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'BUG_TRACKER.csv', label: 'Master Bug Tracker CSV (BUG_TRACKER.csv)', mime: 'text/csv; charset=utf-8' },
  { name: 'CAMERA_SIMULATION_RESULTS.json', label: 'Camera Simulation Results (CAMERA_SIMULATION_RESULTS.json)', mime: 'application/json; charset=utf-8' },
  { name: 'GARMENT_MEASUREMENT_ACCURACY.csv', label: 'Garment Measurement Accuracy CSV (GARMENT_MEASUREMENT_ACCURACY.csv)', mime: 'text/csv; charset=utf-8' },
  { name: 'OPTITEX_INTEROPERABILITY_REPORT.md', label: 'Optitex Interoperability & DXF Audit (OPTITEX_INTEROPERABILITY_REPORT.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'CROSS_PLATFORM_TEST_MATRIX.md', label: 'Cross-Platform Test Matrix (CROSS_PLATFORM_TEST_MATRIX.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'STRESS_TEST_REPORT.md', label: 'Stress & Reliability Report (STRESS_TEST_REPORT.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'REGRESSION_TEST_RESULTS.json', label: 'Regression Test Results (REGRESSION_TEST_RESULTS.json)', mime: 'application/json; charset=utf-8' },
  { name: 'FINAL_RELEASE_GATE_REPORT.md', label: 'Final Release Gate Report (FINAL_RELEASE_GATE_REPORT.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'scanCAD-v0.2.0-Final-Source.zip', label: 'v0.2.0-alpha.0 FINAL Complete Source Archive (.zip — prior milestone)', mime: 'application/zip' },
  { name: 'scanCAD-v0.2.0-Final-Source.zip.sha256', label: 'v0.2.0 FINAL Source SHA-256', mime: 'text/plain; charset=utf-8' },
  { name: 'FINAL_BLOCKER_REMEDIATION_REPORT.md', label: 'Final Blocker Remediation Report (BUG-AND-003, 004, 011, 012 + API 28 + Git change inventory)', mime: 'text/markdown; charset=utf-8' },
  { name: 'scanCAD-v0.2.0-Complete-Source.zip', label: 'v0.2.0-alpha.0 Complete Source Archive (.zip — Desktop + Android Companion + Rust crates + CI + QA)', mime: 'application/zip' },
  { name: 'scanCAD-v0.2.0-Complete-Source.zip.sha256', label: 'v0.2.0 Complete Source SHA-256', mime: 'text/plain; charset=utf-8' },
  { name: 'scanCAD-Complete-Project-Handover-v0.2.0.zip', label: 'Complete Project Handover Pack v0.2.0 (.zip — PROJECT_HANDOVER + prompts + CI + all QA reports)', mime: 'application/zip' },
  { name: 'scanCAD-Android-Complete-Bundle.zip', label: 'scanCAD Capture Android Bundle (.zip — Kotlin/Compose/CameraX + JNI + CI + QA docs; APK NOT built in sandbox)', mime: 'application/zip' },
  { name: 'scanCAD-Android-Complete-Bundle.zip.sha256', label: 'Android Bundle SHA-256', mime: 'text/plain; charset=utf-8' },
  { name: 'scanCAD-Native-Build-Kit-v0.2.0.zip', label: 'Resumable Native Build Kit v0.2.0 (.zip — build_all_v020.sh + Ubuntu/Windows packaging + CI + prompts)', mime: 'application/zip' },
  { name: 'scanCAD-Independent-QA-Suite.zip', label: 'Independent QA Suite (.zip — security_hardening.rs + independent_garment_metrology.rs + desktop_mobile_e2e.rs + reports)', mime: 'application/zip' },
  { name: 'scanCAD-Camera-Simulation-Lab.zip', label: 'Camera Simulation Lab (.zip — 12-profile deterministic simulator + docs)', mime: 'application/zip' },
  { name: 'scanCAD-Garment-Measurement-Lab.zip', label: 'Garment Measurement Lab (.zip — geometry crate + independent metrology + lab docs)', mime: 'application/zip' },
  { name: 'scanCAD-Optitex-Acceptance-Pack.zip', label: 'Optitex PDS 25 Acceptance Pack (.zip — synthetic fixtures + worksheet + format matrix; import NOT_RUN)', mime: 'application/zip' },
  { name: 'scanCAD-Android-Local-Testing-Kit.zip', label: 'Android Local Testing Kit (.zip — Galaxy M20 checklist + prompts + scripts)', mime: 'application/zip' },
  { name: 'scanCAD-Android-Local-Testing-Kit.zip.sha256', label: 'Android Testing Kit SHA-256', mime: 'text/plain; charset=utf-8' },
  { name: 'SOURCE_AUDIT_REPORT.md', label: 'Independent Source Audit Report (SOURCE_AUDIT_REPORT.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'REQUIREMENTS_TRACEABILITY_MATRIX.md', label: 'Requirements Traceability Matrix (REQUIREMENTS_TRACEABILITY_MATRIX.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'OPTITEX_PDS25_FORMAT_MATRIX.md', label: 'Optitex PDS 25 Format Compatibility Matrix (OPTITEX_PDS25_FORMAT_MATRIX.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'CODEX_COMPLETE_NATIVE_BUILD_PROMPT.md', label: 'Codex Complete Native Build Prompt (CODEX_COMPLETE_NATIVE_BUILD_PROMPT.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'ANTIGRAVITY_INDEPENDENT_QA_PROMPT.md', label: 'Antigravity Independent QA Prompt (ANTIGRAVITY_INDEPENDENT_QA_PROMPT.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'scanCAD-Android-QA-Report.md', label: 'Android QA Report (scanCAD-Android-QA-Report.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'scanCAD-Android-Test-Results.json', label: 'Android Test Results (scanCAD-Android-Test-Results.json)', mime: 'application/json; charset=utf-8' },
  { name: 'scanCAD-Android-Compatibility-Matrix.md', label: 'Android Compatibility Matrix (scanCAD-Android-Compatibility-Matrix.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'scanCAD-Mobile-Transfer-Protocol.md', label: 'Transfer Protocol Spec (scanCAD-Mobile-Transfer-Protocol.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'scanCAD-Android-Bug-Tracker.csv', label: 'Bug Tracker CSV (scanCAD-Android-Bug-Tracker.csv)', mime: 'text/csv; charset=utf-8' },
  { name: 'SHA256SUMS.txt', label: 'Master SHA-256 Checksums (SHA256SUMS.txt)', mime: 'text/plain; charset=utf-8' },
  { name: 'scanCAD-Complete-Source.zip', label: 'v0.1.0 Baseline Source Archive (.zip — rebuild locally if cleared by sandbox reset)', mime: 'application/zip' },
  { name: 'scanCAD-Windows-x64-Setup.exe', label: 'v0.1.0 Windows x64 Installer (.exe — rebuild locally via build_all_v020.sh)', mime: 'application/vnd.microsoft.portable-executable' },
  { name: 'scanCAD-Windows-x64-Portable.zip', label: 'v0.1.0 Windows x64 Portable Archive (.zip — rebuild locally via build_all_v020.sh)', mime: 'application/zip' },
  { name: 'scanCAD-Ubuntu-amd64.deb', label: 'v0.1.0 Ubuntu x86_64 Installer (.deb — rebuild locally via build_all_v020.sh)', mime: 'application/vnd.debian.binary-package' },
  { name: 'scanCAD-Ubuntu-x86_64-Portable.tar.gz', label: 'v0.1.0 Ubuntu x86_64 Portable Archive (.tar.gz — rebuild locally via build_all_v020.sh)', mime: 'application/gzip' },
  { name: 'scanCAD-Complete-Release-Bundle.zip', label: 'v0.1.0 Complete Release Bundle (.zip — rebuild locally via build_all_v020.sh)', mime: 'application/zip' },
];

const DIST_DIR = path.join(ROOT, 'dist');

function readChecksums() {
  const map = new Map();
  try {
    const raw = fs.readFileSync(path.join(DIST_DIR, 'SHA256SUMS.txt'), 'utf8');
    for (const line of raw.split(/\r?\n/)) {
      const m = line.trim().match(/^([0-9a-f]{64})\s+\*?(.+)$/i);
      if (m) map.set(m[2], m[1]);
    }
  } catch {
    // Missing SHA256SUMS.txt handled gracefully
  }
  return map;
}

function renderDownloadsSection() {
  const checksums = readChecksums();
  const rows = ALLOWED_DOWNLOADS.map((item) => {
    const full = path.join(DIST_DIR, item.name);
    let sizeLabel = 'missing';
    let available = false;
    try {
      const st = fs.statSync(full);
      if (st.isFile()) {
        sizeLabel = st.size >= 1024 * 1024
          ? `${(st.size / (1024 * 1024)).toFixed(2)} MiB (${st.size.toLocaleString('en-US')} B)`
          : `${st.size.toLocaleString('en-US')} B`;
        available = true;
      }
    } catch {
      available = false;
    }
    const sha = checksums.get(item.name) || 'see manifest';
    const action = available
      ? `<a href="/download/${encodeURIComponent(item.name)}" style="color:#38bdf8;font-weight:600;text-decoration:none;">Download</a>`
      : `<span style="color:#94a3b8;">not present</span>`;
    return `<tr>
      <td style="padding:7px 10px;border-bottom:1px solid #2d323b;font-family:ui-monospace,SFMono-Regular,monospace;font-size:12px;">${escapeHtml(item.name)}<div style="font-family:system-ui,sans-serif;font-size:11.5px;color:#98a1b0;margin-top:2px;">${escapeHtml(item.label)}</div></td>
      <td style="padding:7px 10px;border-bottom:1px solid #2d323b;font-size:12px;white-space:nowrap;">${escapeHtml(sizeLabel)}</td>
      <td style="padding:7px 10px;border-bottom:1px solid #2d323b;font-family:ui-monospace,SFMono-Regular,monospace;font-size:11px;color:#94a3b8;word-break:break-all;">${escapeHtml(sha)}</td>
      <td style="padding:7px 10px;border-bottom:1px solid #2d323b;font-size:12px;white-space:nowrap;">${action}</td>
    </tr>`;
  }).join('');

  return `<section style="margin:16px 20px 0;padding:14px 18px;background:#1b1e23;border:1px solid #2d323b;border-radius:8px;">
    <h2 style="margin:0 0 8px;font-size:14px;color:#e6e9ee;">Verified Release Artifacts — Windows-First (<code>dist/</code>)</h2>
    <p style="margin:0 0 10px;font-size:12px;color:#98a1b0;">Direct read-only downloads of <strong>Windows x64 cross-compiled</strong> (<code>x86_64-pc-windows-gnullvm</code> + NSIS v3.08, UCRT system DLLs only) and preserved <strong>Ubuntu x86_64</strong> preview releases. Native Windows execution, MSVC build, hardware cameras, physical metrology, and Optitex PDS 25 remain <strong>NOT_RUN</strong>.</p>
    <div style="overflow-x:auto;">
      <table style="width:100%;border-collapse:collapse;color:#cbd5e1;">
        <thead>
          <tr style="text-align:left;font-size:11.5px;color:#98a1b0;">
            <th style="padding:6px 10px;border-bottom:1px solid #2d323b;">Artifact</th>
            <th style="padding:6px 10px;border-bottom:1px solid #2d323b;">Size</th>
            <th style="padding:6px 10px;border-bottom:1px solid #2d323b;">SHA-256</th>
            <th style="padding:6px 10px;border-bottom:1px solid #2d323b;">File</th>
          </tr>
        </thead>
        <tbody>${rows}</tbody>
      </table>
    </div>
  </section>`;
}

function renderPage(selectedDoc) {
  const docName = ALLOWED_DOCS.includes(selectedDoc) ? selectedDoc : 'STATUS.md';
  const content = readDocSafe(docName) ?? `Unable to read ${docName}`;
  const navLinks = ALLOWED_DOCS.map((name) => {
    const active = name === docName;
    return `<a href="/?doc=${encodeURIComponent(name)}" class="${active ? 'active' : ''}">${escapeHtml(name)}</a>`;
  }).join('');

  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>scanCAD by Nexvora — Release Artifacts &amp; Status</title>
  <style>
    :root { color-scheme: dark; }
    * { box-sizing: border-box; }
    body { margin: 0; font-family: system-ui, -apple-system, sans-serif; background: #141619; color: #e6e9ee; }
    header { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; padding: 14px 20px; background: #1b1e23; border-bottom: 1px solid #2d323b; }
    header h1 { margin: 0; font-size: 16px; font-weight: 600; }
    header span { font-size: 12px; color: #98a1b0; }
    .notice { margin: 16px 20px 0; padding: 12px 16px; background: #1b1e23; border: 1px solid #2d323b; border-radius: 6px; font-size: 13px; color: #cbd5e1; line-height: 1.5; }
    .notice strong { color: #f59e0b; }
    main { display: grid; grid-template-columns: 220px 1fr; gap: 20px; padding: 16px 20px 32px; }
    nav { display: flex; flex-direction: column; gap: 4px; }
    nav a { padding: 8px 10px; border-radius: 6px; text-decoration: none; color: #cbd5e1; font-size: 13px; font-family: ui-monospace, SFMono-Regular, monospace; }
    nav a:hover { background: #23272e; }
    nav a.active { background: rgba(56, 189, 248, 0.14); color: #38bdf8; }
    article { min-width: 0; background: #1b1e23; border: 1px solid #2d323b; border-radius: 8px; padding: 18px 20px; }
    article h2 { margin: 0 0 12px; font-size: 15px; font-family: ui-monospace, SFMono-Regular, monospace; color: #e6e9ee; }
    pre { margin: 0; white-space: pre-wrap; word-break: break-word; font-family: ui-monospace, SFMono-Regular, monospace; font-size: 12.5px; line-height: 1.6; color: #cbd5e1; }
    @media (max-width: 768px) { main { grid-template-columns: 1fr; } }
  </style>
</head>
<body>
  <header>
    <h1>scanCAD by Nexvora</h1>
    <span>Native Rust Desktop Repository · Verified Artifacts &amp; Read-Only Status</span>
  </header>
  <div class="notice">
    <strong>Notice:</strong> scanCAD is a native Rust desktop application (<code>Cargo.toml</code>, <code>crates/</code>, <code>apps/</code>).
    This endpoint serves verified native build downloads and read-only status files only — it is <strong>not</strong> a web substitute for the desktop application.
  </div>
  ${renderDownloadsSection()}
  <main>
    <nav aria-label="Repository tracking files">${navLinks}</nav>
    <article>
      <h2>${escapeHtml(docName)}</h2>
      <pre>${escapeHtml(content)}</pre>
    </article>
  </main>
</body>
</html>`;
}

const server = http.createServer((req, res) => {
  const url = new URL(req.url || '/', 'http://localhost');
  if (url.pathname === '/health') {
    res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
    res.end(JSON.stringify({ status: 'ok', mode: 'read-only-handoff-status' }));
    return;
  }
  if (url.pathname.startsWith('/download/')) {
    let requested;
    try {
      requested = decodeURIComponent(url.pathname.slice('/download/'.length));
    } catch {
      res.writeHead(400, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('Bad Request');
      return;
    }
    if (requested.includes('..') || requested.includes('/') || requested.includes('\\') || requested.includes('\0')) {
      res.writeHead(400, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('Bad Request');
      return;
    }
    const entry = ALLOWED_DOWNLOADS.find((d) => d.name === requested);
    if (!entry) {
      res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('Not found');
      return;
    }
    const resolved = path.resolve(DIST_DIR, entry.name);
    if (!resolved.startsWith(path.resolve(DIST_DIR) + path.sep)) {
      res.writeHead(403, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('Forbidden');
      return;
    }
    try {
      const st = fs.statSync(resolved);
      if (!st.isFile()) {
        res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
        res.end('Not found');
        return;
      }
      res.writeHead(200, {
        'Content-Type': entry.mime,
        'Content-Length': st.size,
        'Content-Disposition': `attachment; filename="${entry.name}"`,
        'X-Content-Type-Options': 'nosniff',
      });
      fs.createReadStream(resolved).pipe(res);
    } catch {
      res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('Artifact unavailable');
    }
    return;
  }
  if (url.pathname !== '/') {
    res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
    res.end('Not found');
    return;
  }
  const doc = url.searchParams.get('doc') || 'STATUS.md';
  const html = renderPage(doc);
  res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
  res.end(html);
});

server.listen(PORT, HOST, () => {
  console.log(`scanCAD by Nexvora read-only status & release download viewer listening on http://${HOST}:${PORT}`);
});
