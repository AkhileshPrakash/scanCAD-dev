$ErrorActionPreference = "Stop"

Write-Host "=== scanCAD by Nexvora — Windows Toolchain Check ==="
Get-Command rustc -ErrorAction SilentlyContinue | ForEach-Object { rustc --version }
Get-Command cargo -ErrorAction SilentlyContinue | ForEach-Object { cargo --version }
Get-Command clang -ErrorAction SilentlyContinue | ForEach-Object { clang --version | Select-Object -First 1 }
Get-Command cmake -ErrorAction SilentlyContinue | ForEach-Object { cmake --version | Select-Object -First 1 }
Get-Command python -ErrorAction SilentlyContinue | ForEach-Object { python --version }
Write-Host ""
Write-Host "Windows P2+ prerequisites (install manually after reviewing):"
Write-Host "  - Visual Studio Build Tools (MSVC x64 C++ workload + Windows SDK)"
Write-Host "  - Rust x86_64-pc-windows-msvc"
Write-Host "  - LLVM/Clang + CMake + audited OpenCV 4.x (e.g. vcpkg)"
