# Build the Windows release and zip it into dist\gitwall-<version>.zip.
# Needs: Rust with the MSVC toolchain. Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\package.ps1 [-AllowDirty]
param([switch]$AllowDirty)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
# A release holds only committed code, so anyone can check out what went into it. -AllowDirty
# packages uncommitted changes too, for a test.
if (-not $AllowDirty -and (git status --porcelain)) {
    throw 'Commit or stash your changes first, or pass -AllowDirty to package them for a test.'
}
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

# RUSTFLAGS replaces the flags in .cargo\config.toml, so it repeats them, then keeps local folder
# names (home directory, user name) out of the exe. The build goes to its own folder so these
# flags don't force a full rebuild of the normal one.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME\.cargo" }
$env:RUSTFLAGS = "-C target-feature=+crt-static -C control-flow-guard " +
    "--remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=gitwall --remap-path-prefix=$cargoHome=cargo -C link-arg=/PDBALTPATH:gitwall.pdb"
$env:CARGO_TARGET_DIR = 'target\package'
try { cargo build --locked --release; if ($LASTEXITCODE) { throw 'Build failed' } }
finally { Remove-Item Env:RUSTFLAGS, Env:CARGO_TARGET_DIR }

# The exe must have what .cargo\config.toml and build.rs ask for: the C runtime built in, Control
# Flow Guard, shadow stacks, and its DLLs from System32.
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$dumpbin = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
    -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Select-Object -First 1
if (-not $dumpbin) { throw 'dumpbin.exe not found: install the Visual Studio C++ build tools' }
$exe = 'target\package\release\gitwall.exe'
$imports = & $dumpbin /nologo /dependents $exe
$headers = & $dumpbin /nologo /headers /loadconfig $exe
$missing = @(
    if ($imports -match 'vcruntime|msvcp|ucrtbase|api-ms-win-crt') { 'the C runtime built in' }
    if (-not ($headers -match 'Control Flow Guard')) { 'Control Flow Guard' }
    if (-not ($headers -match 'CET compatible')) { 'shadow stacks' }
    if (-not ($headers -match ' 0800 Dependent Load Flag')) { 'DLLs from System32' }
)
if ($missing) { throw "gitwall.exe lacks $($missing -join ', ')" }

$out = 'dist\gitwall'
Remove-Item dist -Recurse -Force -ErrorAction SilentlyContinue
New-Item $out -ItemType Directory | Out-Null
Copy-Item target\package\release\gitwall.exe $out
Set-Content "$out\calendar.json" "{`r`n  `"events`": []`r`n}"
Copy-Item scripts\release-readme.txt "$out\README.txt"
# Windows' own tar writes zip paths with forward slashes, as the zip format has them; Windows
# PowerShell's Compress-Archive writes backslashes, which other unzip tools take as part of a name.
& "$env:SystemRoot\System32\tar.exe" -a -cf "dist\gitwall-$version.zip" -C dist gitwall
if ($LASTEXITCODE) { throw 'Zipping failed' }
"dist\gitwall-$version.zip"
