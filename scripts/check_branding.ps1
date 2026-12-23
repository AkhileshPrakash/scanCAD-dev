$ErrorActionPreference = "Stop"

# Official release branding verification for scanCAD by Nexvora (Windows PowerShell).
$required = @("LICENSE", "AUTHORS", "NOTICE", "TRADEMARKS.md", "BRANDING.md")
foreach ($f in $required) {
    if (-not (Test-Path $f)) {
        Write-Error "FAIL: missing required file: $f"
    }
}

$targets = @("README.md", "BRANDING.md", "START_AI_STUDIO.md", "AGENTS.md", "Cargo.toml", "docs", "crates", "apps", "scripts", "qa", "packaging")
$files = Get-ChildItem -Path $targets -Recurse -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike "check_branding.*" }
$matches = Select-String -Path $files -Pattern "Nexvor([^a]|$)" -CaseSensitive:$false
if ($matches) {
    $matches | ForEach-Object { Write-Host "$($_.Path):$($_.LineNumber): $($_.Line)" }
    Write-Error "FAIL: stale 'Nexvor' reference detected"
}

Write-Host "PASS: scanCAD by Nexvora branding check passed"
