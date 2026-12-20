# Writes THIRD-PARTY-LICENSES.txt: every crate that goes into gitwall.exe, with its licence and the
# licence files it ships, each distinct text once, with authors' email addresses left out. Run it from the repository root after changing
# a dependency, and commit the result: the control panel shows the file.
$ErrorActionPreference = 'Stop'
$target = 'x86_64-pc-windows-msvc'
$dirs = @{}
foreach ($p in (cargo metadata --format-version 1 --filter-platform $target | ConvertFrom-Json).packages) {
    $dirs["$($p.name) $($p.version)"] = Split-Path $p.manifest_path
}
$texts = @{}   # licence text -> crates that ship it
$bare = @()    # crates that ship no licence file
$crates = cargo tree -e normal --target $target --prefix none --format '{p}|{l}' |
    ForEach-Object { $_ -replace ' \((\*|proc-macro)\)', '' } | Sort-Object -Unique |
    Where-Object { $_ -and $_ -notmatch ' \(' }
foreach ($line in $crates) {
    $id, $license = $line -split '\|'
    $name, $version = $id -split ' v'
    $files = Get-ChildItem $dirs["$name $version"] -File | Where-Object Name -Match '^(LICENSE|LICENCE|COPYING|UNLICENSE|NOTICE)'
    if (-not $files) { $bare += "$name $version ($license)"; continue }
    foreach ($f in $files) {
        $text = ((Get-Content $f.FullName -Raw) -replace "`r`n", "`n" -replace '[\w.+-]+@[\w-]+(\.[\w-]+)+', '(email omitted)').Trim()
        $texts[$text] = @($texts[$text]) + "$name $version ($license)" | Where-Object { $_ }
    }
}
$out = @("Third-party licences", "", "gitwall is MIT licensed (see the MIT License). It is built from the Rust crates below, each under the licence named. Every distinct licence text is given once, under the crates that ship it.", "")
foreach ($e in ($texts.GetEnumerator() | Sort-Object { $_.Value[0] })) {
    $out += ('=' * 72), "Used by:"
    $out += $e.Value | Sort-Object -Unique | ForEach-Object { "  $_" }
    $out += '', $e.Key, ''
}
if ($bare) { $out += ('=' * 72), "Crates that ship no licence file; they are used under the licence named:"; $out += $bare | ForEach-Object { "  $_" } }
[IO.File]::WriteAllText("$PWD\THIRD-PARTY-LICENSES.txt", ($out -join "`n") + "`n", (New-Object Text.UTF8Encoding $false))
