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
  { name: 'scanCAD-Complete-Source.zip', label: 'Complete Reproducible Source Archive (.zip — hardened Stage 18–22 + PROJECT_HANDOVER)', mime: 'application/zip' },
  { name: 'scanCAD-Complete-Source.zip.sha256', label: 'Complete Source Archive SHA-256', mime: 'text/plain; charset=utf-8' },
  { name: 'scanCAD-Source-Recovery.tar.gz', label: 'Source Recovery Archive (.tar.gz — verified snapshot)', mime: 'application/gzip' },
  { name: 'scanCAD-Source-Recovery.tar.gz.sha256', label: 'Source Recovery Archive SHA-256', mime: 'text/plain; charset=utf-8' },
  { name: 'scanCAD-Windows-x64-Setup.exe', label: 'Windows 10/11 x64 Installer (.exe — NSIS cross-built; native Windows runtime NOT VERIFIED)', mime: 'application/vnd.microsoft.portable-executable' },
  { name: 'scanCAD-Windows-x64-Portable.zip', label: 'Windows 10/11 x64 Portable Archive (.zip — PE32+ UCRT EXEs, docs, samples, SHA256SUMS)', mime: 'application/zip' },
  { name: 'scanCAD-Ubuntu-amd64.deb', label: 'Ubuntu 22.04/24.04 x86_64 Installer (.deb — GUI + CLI + runtime docs)', mime: 'application/vnd.debian.binary-package' },
  { name: 'scanCAD-Ubuntu-x86_64-Portable.tar.gz', label: 'Ubuntu x86_64 Portable Archive (.tar.gz — GUI + CLI + docs)', mime: 'application/gzip' },
  { name: 'scanCAD-Optitex-Acceptance-Pack.zip', label: 'Optitex PDS 25 Acceptance Pack (.zip — AAMA/ASTM/Generic DXF + reference dims + checklists)', mime: 'application/zip' },
  { name: 'scanCAD-Local-Testing-Kit.zip', label: 'Local Testing Kit (.zip — Codex/Antigravity prompts + verification checklists)', mime: 'application/zip' },
  { name: 'scanCAD-PROJECT-HANDOVER.zip', label: 'Project Handover Archive (.zip — updated PROJECT_HANDOVER + inventory)', mime: 'application/zip' },
  { name: 'scanCAD-Complete-Release-Bundle.zip', label: 'Final Complete Release Bundle (.zip — 01-Windows..11-Native-Build-Kit)', mime: 'application/zip' },
  { name: 'RELEASE_MANIFEST.json', label: 'Verified Release Manifest (RELEASE_MANIFEST.json)', mime: 'application/json; charset=utf-8' },
  { name: 'SHA256SUMS.txt', label: 'SHA-256 Checksums (SHA256SUMS.txt)', mime: 'text/plain; charset=utf-8' },
  { name: 'BUILD_REPORT.md', label: 'Build Report (BUILD_REPORT.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'FINAL_QA_REPORT.md', label: 'Final QA Report (FINAL_QA_REPORT.md)', mime: 'text/markdown; charset=utf-8' },
  { name: 'KNOWN_LIMITATIONS.md', label: 'Known Limitations (KNOWN_LIMITATIONS.md)', mime: 'text/markdown; charset=utf-8' },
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
    const requested = decodeURIComponent(url.pathname.slice('/download/'.length));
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
  const doc = url.searchParams.get('doc') || 'STATUS.md';
  const html = renderPage(doc);
  res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
  res.end(html);
});

server.listen(PORT, HOST, () => {
  console.log(`scanCAD by Nexvora read-only status & release download viewer listening on http://${HOST}:${PORT}`);
});
