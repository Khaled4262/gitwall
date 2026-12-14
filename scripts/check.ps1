# Automatic part of TESTING.md: runs the release build from a fresh folder and checks that it
# starts, fills every monitor, runs only once, passes the mouse on, pauses behind a maximized
# window and quits cleanly. Usage, after `cargo build --release`:
#   powershell -ExecutionPolicy Bypass -File scripts\check.ps1
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot '..\target\release\gitwall.exe'
if (-not (Test-Path $exe)) { throw 'Build first: cargo build --release' }
if (Get-Process gitwall -ErrorAction SilentlyContinue) { throw 'Quit gitwall (and Lively Wallpaper) first.' }

Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Win {
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32")] static extern bool EnumChildWindows(IntPtr p, Each f, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool SetProcessDPIAware();
  static string Class(IntPtr h) { var s = new StringBuilder(64); GetClassName(h, s, 64); return s.ToString(); }
  static List<IntPtr> Find(IntPtr parent, string cls) {
    var r = new List<IntPtr>(); Each f = (h, l) => { if (Class(h) == cls) r.Add(h); return true; };
    if (parent == IntPtr.Zero) EnumWindows((h, l) => { EnumChildWindows(h, f, l); return true; }, IntPtr.Zero);
    else EnumChildWindows(parent, f, IntPtr.Zero);
    return r;
  }
  static Win() { SetProcessDPIAware(); }
  public static List<IntPtr> Hosts() { return Find(IntPtr.Zero, "gitwallHost"); }
  public static bool HasPage(IntPtr host) { return Find(host, "Chrome_RenderWidgetHostHWND").Count > 0; }
  public static bool Showing(IntPtr host) { var v = Find(host, "WRY_WEBVIEW"); return v.Count > 0 && IsWindowVisible(v[0]); }
}
'@

$failed = 0
function Check($name, $ok) {
    if ($ok) { Write-Host "PASS  $name" -ForegroundColor Green } else { Write-Host "FAIL  $name" -ForegroundColor Red; $script:failed++ }
}

# gitwall points the Start menu shortcut and the sign-in entry at the exe it runs; put them back afterwards.
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\gitwall.lnk"
$linkBackup = if (Test-Path $link) { [IO.File]::ReadAllBytes($link) }
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$runBackup = (Get-ItemProperty $run -ErrorAction SilentlyContinue).gitwall

$dir = Join-Path $env:TEMP 'gitwall-check'
Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
New-Item $dir -ItemType Directory | Out-Null
Copy-Item $exe $dir
$app = Start-Process "$dir\gitwall.exe" -WorkingDirectory $dir -PassThru
try {
    Start-Sleep 8
    Check 'starts and keeps running' (-not $app.HasExited)
    $log = Get-Content "$dir\gitwall-log.txt" -ErrorAction SilentlyContinue
    $screens = @($log | Where-Object { $_ -match ': monitor (\S+ at \S+); wallpaper window (\S+ at \S+);' } | ForEach-Object { $Matches[1] -eq $Matches[2] })
    Check 'finds the desktop' ($log -match '^desktop: (raised|classic)')
    Check "fills all $($screens.Count) monitor(s) exactly" ($screens.Count -gt 0 -and -not ($screens -contains $false))
    $hosts = [Win]::Hosts()
    # A paused wallpaper (behind a maximized window) has no page window until it resumes.
    $unwired = $hosts | Where-Object { [Win]::Showing($_) -and -not [Win]::HasPage($_) }
    Check 'mouse is wired to every playing wallpaper' ($hosts.Count -eq $screens.Count -and -not $unwired)

    $second = Start-Process "$dir\gitwall.exe" -WorkingDirectory $dir -PassThru
    Start-Sleep 3
    Check 'a second launch does not start a second copy' ($second.HasExited -and -not $app.HasExited)

    # A maximized window in its own process, so Windows lets it come to the front.
    $showing = { @($hosts | Where-Object { [Win]::Showing($_) }).Count }
    $before = & $showing
    $form = "Add-Type -AssemblyName System.Windows.Forms; (New-Object Windows.Forms.Form -Property @{ Text = 'gitwall check'; WindowState = 'Maximized' }).ShowDialog()"
    $cover = Start-Process powershell -ArgumentList '-NoProfile', '-WindowStyle', 'Hidden', '-Command', $form -PassThru
    Start-Sleep 6
    $during = & $showing
    Stop-Process -Id $cover.Id
    Start-Sleep 4
    $after = & $showing
    Write-Host "      wallpapers showing: $before before, $during with the window, $after after"
    Check 'pauses behind a maximized window and resumes' ($during -lt $before -and $after -eq $before)
} finally {
    $quit = [Threading.EventWaitHandle]::new($false, [Threading.EventResetMode]::ManualReset, 'gitwall-quit')
    [void]$quit.Set()
    $exited = $app.WaitForExit(5000)
    [void]$quit.Reset()
    $quit.Close()
    Check 'quits cleanly' $exited
    Check 'removes its wallpaper windows' ([Win]::Hosts().Count -eq 0)
    if ($linkBackup) { [IO.File]::WriteAllBytes($link, $linkBackup) } else { Remove-Item $link -ErrorAction SilentlyContinue }
    if ($runBackup) { Set-ItemProperty $run gitwall $runBackup }
    Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host $(if ($failed) { "$failed check(s) failed" } else { 'All checks passed. Now go through the rest of TESTING.md.' })
exit $failed
