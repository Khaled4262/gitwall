# Build the Windows release and zip it into dist\gitwall-<version>.zip.
# Needs: Rust with the MSVC toolchain. Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\package.ps1
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

# RUSTFLAGS replaces the flags in .cargo\config.toml, so it repeats them, then keeps local folder
# names (home directory, user name) out of the exe. The build goes to its own folder so these
# flags don't force a full rebuild of the normal one.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME\.cargo" }
$env:RUSTFLAGS = "-C target-feature=+crt-static -C control-flow-guard " +
    "--remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=gitwall --remap-path-prefix=$cargoHome=cargo -C link-arg=/PDBALTPATH:gitwall.pdb"
$env:CARGO_TARGET_DIR = 'target\package'
try { cargo build --release; if ($LASTEXITCODE) { throw 'Build failed' } }
finally { Remove-Item Env:RUSTFLAGS, Env:CARGO_TARGET_DIR }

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
