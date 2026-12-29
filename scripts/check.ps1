# Automatic part of TESTING.md: runs the release build from a fresh folder and checks that it
# starts, fills every monitor, runs only once, keeps the panel on its own page, passes the mouse
# on, pauses behind a maximized window, plays every kind of wallpaper (shaders and scenes too),
# loads a crashed web wallpaper again and keeps its crash dump on the PC until the next start,
# draws the calendar over a page without giving it the events, feeds live system and music data,
# but to an added wallpaper only once allowed, keeps an added wallpaper offline until it may use
# the internet, frees the graphics card while hidden, keeps its settings, leaves out a wallpaper
# it was still loading when it stopped, quits cleanly, and removes itself from the PC when asked.
# The build under test keeps its data, shortcuts and start with Windows in a folder and a registry
# key of their own, so an installed gitwall stays as it is, also when this script is stopped halfway.
# While the screen is locked it checks that everything pauses instead of what plays. First it
# runs the unit tests that need a desktop, which `cargo test` leaves out.
# Usage, after `cargo build --release` (or pass -Exe dist\gitwall\gitwall.exe to check a release):
#   powershell -ExecutionPolicy Bypass -File scripts\check.ps1
param([string]$Exe = (Join-Path $PSScriptRoot '..\target\release\gitwall.exe'))
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Exe)) { throw 'Build first: cargo build --release' }
if (Get-Process gitwall -ErrorAction SilentlyContinue) { throw 'Quit gitwall (and Lively Wallpaper) first.' }
# Versions up to 0.1.4 know no test folder: they would use, and remove, an installed gitwall's data.
if (-not [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($Exe)).Contains('GITWALL_TEST_ROOT')) {
    throw "$Exe has no test folder, so checking it could remove an installed gitwall's data. Check a newer build."
}

# Everything the checks make: the exe with its settings and wallpapers in $dir, and in $root what
# gitwall keeps elsewhere on a PC. What a run that was stopped left there goes first.
$base = Join-Path $env:TEMP 'gitwall-check'
$dir = "$base\gitwall"
$root = "$base\root"
$data = "$root\data"
$link = "$root\Start menu\gitwall.lnk"
$desktopLink = "$root\Desktop\gitwall.lnk"
$testKey = 'HKCU:\Software\gitwall-check'
$run = "$testKey\Run"
Remove-Item $base, $testKey -Recurse -Force -ErrorAction SilentlyContinue
if (Test-Path $base) { throw "Couldn't empty $base. Close what uses it, then run this again." }
New-Item $dir, "$root\Start menu", "$root\Desktop" -ItemType Directory | Out-Null

# What an installed gitwall has on this PC: its data, its shortcuts and its start with Windows.
function Get-Installed {
    $links = 'Programs', 'Desktop' | ForEach-Object { Join-Path ([Environment]::GetFolderPath($_)) 'gitwall.lnk' }
    $files = Get-ChildItem "$env:LOCALAPPDATA\gitwall" -Recurse -Force -ErrorAction SilentlyContinue
    # A folder goes by its name alone, as Windows lists its new time late.
    $files | ForEach-Object { if ($_.PSIsContainer) { $_.FullName } else { "$($_.FullName) $($_.Length) $($_.LastWriteTimeUtc.Ticks)" } }
    $links | Where-Object { Test-Path $_ } | ForEach-Object { "$_ $((Get-FileHash $_).Hash) $((Get-Item $_).LastWriteTimeUtc.Ticks)" }
    (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue).gitwall
}
$installed = (Get-Installed) -join "`n"

# Stops the checks unless the gitwall they started made its browser profile and shortcut in $root,
# which was empty before.
function Assert-TestFolder {
    if (-not (Test-Path "$data\WebView2-offline*") -or -not (Test-Path $link)) {
        throw "gitwall isn't using its test folder, so the checks stopped before they could change an installed one."
    }
}

Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Win {
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32")] static extern bool EnumChildWindows(IntPtr p, Each f, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool SetProcessDPIAware();
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  public static bool Locked() { return GetForegroundWindow() == IntPtr.Zero; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  // The class and title of the window in front, for a report of what is covering the wallpapers.
  public static string Front() {
    var h = GetForegroundWindow(); var t = new StringBuilder(128); GetWindowText(h, t, 128);
    return Class(h) + " \"" + t + "\"";
  }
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
  public static bool CardsShowing() { foreach (var h in Hosts()) foreach (var c in Find(h, "gitwallCards")) if (IsWindowVisible(c)) return true; return false; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32")] static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  // Closes gitwall's question with Esc's answer, Don't allow; false if none is open.
  public static bool Dismiss() { var h = FindWindow("#32770", "gitwall"); return h != IntPtr.Zero && PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero); }
  // Presses Allow in it (TDM_CLICK_BUTTON, with the button's id); false if none is open.
  public static bool Allow() { var h = FindWindow("#32770", "gitwall"); return h != IntPtr.Zero && PostMessage(h, 0x466, new IntPtr(100), IntPtr.Zero); }
  [DllImport("user32")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
  // A fingerprint of what the wallpaper windows show now: the sum of a grid of their pixels.
  public static long Frame() {
    long sum = 0;
    foreach (var host in Hosts()) {
      using (var b = new System.Drawing.Bitmap(640, 360)) {
        using (var g = System.Drawing.Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(host, dc, 2); g.ReleaseHdc(dc); }
        for (int y = 0; y < 360; y += 9) for (int x = 0; x < 640; x += 9) sum += b.GetPixel(x, y).ToArgb() & 0xFFFFFF;
      }
    }
    return sum;
  }
}
'@ -ReferencedAssemblies System.Drawing

$failed = 0
$skipped = $false
function Check($name, $ok) {
    if ($ok) { Write-Host "PASS  $name" -ForegroundColor Green } else { Write-Host "FAIL  $name" -ForegroundColor Red; $script:failed++ }
}

# The pages whose address contains $page, from the debugging ports of gitwall's two browsers: one
# for pages that may use the internet, one for those that may not.
function Get-Pages($page) {
    $ports = Get-Content "$data\WebView2*\EBWebView\DevToolsActivePort" -TotalCount 1 -ErrorAction SilentlyContinue
    $targets = foreach ($port in $ports) { try { Invoke-RestMethod "http://127.0.0.1:$port/json" } catch {} }
    $targets | ForEach-Object { $_ } | Where-Object { $_.type -eq 'page' -and $_.url -like "*$page*" }
}

# Runs JavaScript in the first page whose address contains $page and returns the result.
function Invoke-Page($page, $js) {
    $target = Get-Pages $page | Select-Object -First 1
    if (-not $target) { return $null }
    $none = [Threading.CancellationToken]::None
    $ws = New-Object Net.WebSockets.ClientWebSocket
    $ws.ConnectAsync([Uri]$target.webSocketDebuggerUrl, $none).Wait()
    $call = @{ id = 1; method = 'Runtime.evaluate'; params = @{ expression = $js; awaitPromise = $true; returnByValue = $true } }
    $bytes = [Text.Encoding]::UTF8.GetBytes(($call | ConvertTo-Json -Compress))
    $ws.SendAsync([ArraySegment[byte]]$bytes, 'Text', $true, $none).Wait()
    $buffer = New-Object byte[] 1MB
    $reply = New-Object IO.MemoryStream
    do {
        $part = $ws.ReceiveAsync([ArraySegment[byte]]$buffer, $none).Result
        $reply.Write($buffer, 0, $part.Count)
    } until ($part.EndOfMessage)
    $ws.Dispose()
    ([Text.Encoding]::UTF8.GetString($reply.ToArray()) | ConvertFrom-Json).result.result.value
}

# Crashes a page's renderer process, as a fault in the browser or the graphics driver might.
function Stop-Page($target) {
    $none = [Threading.CancellationToken]::None
    $ws = New-Object Net.WebSockets.ClientWebSocket
    $ws.ConnectAsync([Uri]$target.webSocketDebuggerUrl, $none).Wait()
    $bytes = [Text.Encoding]::UTF8.GetBytes('{"id": 1, "method": "Page.crash"}')
    $ws.SendAsync([ArraySegment[byte]]$bytes, 'Text', $true, $none).Wait()
    Start-Sleep 1
    $ws.Dispose()
}

# How many of the connections $server got sent it anything it can read. The browser engine opens a
# connection before it refuses a page the local network, and then sends no request over it, only,
# for https, the start of a TLS handshake.
function Read-Requests($server) {
    $requests = 0
    while ($server.Pending()) {
        $client = $server.AcceptTcpClient()
        $stream = $client.GetStream()
        $stream.ReadTimeout = 1000
        try { if ($stream.ReadByte() -notin -1, 22) { $requests++ } } catch {}
        $client.Close()
    }
    $requests
}

# Shows wallpaper $id on every display, then runs $js in it.
function Test-Wallpaper($id, $page, $js) {
    [void](Invoke-Page panel.html "send({cmd: 'ready'}); send({cmd: 'set', display: '*', id: '$id'}); 1")
    Start-Sleep 4
    Invoke-Page $page $js
}

function Start-Exe {
    # Each browser picks a free port and names it in its profile.
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=0'
    $env:GITWALL_TEST_ROOT = $root
    try { Start-Process "$dir\gitwall.exe" -WorkingDirectory $dir -PassThru }
    finally { Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS, Env:GITWALL_TEST_ROOT }
}

function Start-Gitwall {
    Start-Exe
    Start-Sleep 8
}

function Stop-Gitwall($process) {
    $quit = New-Object Threading.EventWaitHandle $false, ([Threading.EventResetMode]::ManualReset), 'gitwall-quit'
    [void]$quit.Set()
    $exited = $process.WaitForExit(5000)
    [void]$quit.Reset()
    $quit.Close()
    $exited
}

# Unit tests that need a desktop, which CI runners may not have: they are marked #[ignore], so
# `cargo test` leaves them out, and run here, each as a check.
$ErrorActionPreference = 'Continue'
$tests = @(cargo test --locked --release --manifest-path "$PSScriptRoot\..\Cargo.toml" -- --ignored 2>&1 | ForEach-Object { "$_" })
$ErrorActionPreference = 'Stop'
$ran = @($tests -match '^test \S+ \.\.\. \S+$')
foreach ($test in $ran) {
    $null = $test -match '^test (\S+::)?(\S+) \.\.\. (\S+)$'
    Check "$($Matches[2].Replace('_', ' ')) (unit test)" ($Matches[3] -eq 'ok')
}
if (-not $ran -or $LASTEXITCODE) { $tests -notmatch '^\s*(Compiling|Finished|Running|Doc-tests|running|test |$)' | Write-Host }
if (-not $ran) { Check 'runs the unit tests that need a desktop' $false }

Copy-Item $Exe $dir
$today = Get-Date -Format 'yyyy-MM-dd'
Set-Content "$dir\calendar.json" "{ `"events`": [ { `"title`": `"gitwall check event`", `"start`": `"$today`", `"allDay`": true } ] }"
$app = Start-Gitwall
try {
    Check 'starts and keeps running' (-not $app.HasExited)
    Assert-TestFolder
    # A shader the checks draw: colors that drift with time.
    Set-Content "$dir\wallpapers\check shader.wgsl" 'fn wallpaper(pixel: vec2f) -> vec3f { let uv = pixel / globals.resolution; return 0.5 + 0.4 * cos(globals.time + uv.xyx * 2.0 + vec3f(0.0, 2.0, 4.0)); }'
    $log = Get-Content "$dir\gitwall-log.txt" -ErrorAction SilentlyContinue
    $screens = @($log | Where-Object { $_ -match ': monitor (\S+ at \S+); wallpaper window (\S+ at \S+);' } | ForEach-Object { $Matches[1] -eq $Matches[2] })
    Check 'finds the desktop' ($log -match '^desktop: (raised|classic)')
    Check "fills all $($screens.Count) monitor(s) exactly" ($screens.Count -gt 0 -and -not ($screens -contains $false))
    $hosts = [Win]::Hosts()
    # A paused wallpaper (behind a maximized window) has no page window until it resumes.
    $unwired = $hosts | Where-Object { [Win]::Showing($_) -and -not [Win]::HasPage($_) }
    Check 'mouse is wired to every playing wallpaper' ($hosts.Count -eq $screens.Count -and -not $unwired)

    $second = Start-Exe
    Start-Sleep 3
    Check 'a second launch does not start a second copy' ($second.HasExited -and -not $app.HasExited)

    # The panel's window shows only the panel, wherever a link or a script tries to take it.
    [void](Invoke-Page panel.html "location.href = 'https://example.com/'; 1")
    Start-Sleep 2
    Check 'keeps the panel on its own page' ((Get-Pages panel.html) -and -not (Get-Pages example.com))

    if ([Win]::Locked()) {
        # No one can see the screen (it is locked, or the screen saver is on): every wallpaper
        # pauses, and a shader soon gives back the graphics card's memory. What plays, and the
        # maximized window, can only be checked while signed in.
        [void](Test-Wallpaper 'koi-pond' panel.html '1')
        Check 'hides web wallpapers while the screen is locked' (-not ($hosts | Where-Object { [Win]::Showing($_) }))
        [void](Test-Wallpaper 'check shader.wgsl' panel.html '1')
        $frames = 1..2 | ForEach-Object { [Win]::Frame(); Start-Sleep 1 }
        Check 'stops drawing shaders while the screen is locked' ($frames[0] -eq $frames[1])
        Start-Sleep 33
        $app.Refresh()
        Check 'frees the graphics card while the screen is locked' ($app.PrivateMemorySize64 -lt 40MB)
        Write-Host 'SKIP  pausing behind a maximized window, and playing each kind of wallpaper (the screen is locked)' -ForegroundColor Yellow
        $skipped = $true
    } else {
        # A maximized window in its own process, so Windows lets it come to the front.
        $form = @'
Add-Type -AssemblyName System.Windows.Forms
Add-Type 'using System.Runtime.InteropServices; public static class K { [DllImport("user32")] public static extern void keybd_event(byte k, byte s, uint f, System.UIntPtr e); [DllImport("user32")] public static extern bool SetForegroundWindow(System.IntPtr h); }'
$f = New-Object Windows.Forms.Form -Property @{ Text = 'gitwall check'; WindowState = 'Maximized' }
# Windows lets a new window take the front only after a key press; Alt alone does nothing.
$f.Add_Shown({ [K]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [K]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero); [void][K]::SetForegroundWindow($f.Handle) })
[void]$f.ShowDialog()
'@
        $form = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($form))
        # Any maximized window of yours in front, such as a browser, pauses the wallpaper behind it
        # too, and would come to the front again once the window below closes. Minimize them all,
        # and the finally block below brings them back.
        $shell = New-Object -ComObject Shell.Application
        $shell.MinimizeAll()
        Start-Sleep 2
        # Web wallpapers show their page window only while playing, so count those.
        [void](Test-Wallpaper 'koi-pond' panel.html '1')
        $showing = { @($hosts | Where-Object { [Win]::Showing($_) }).Count }
        $before = & $showing
        $cover = Start-Process powershell -ArgumentList '-NoProfile', '-WindowStyle', 'Hidden', '-EncodedCommand', $form -PassThru
        Start-Sleep 6
        $during = & $showing
        Stop-Process -Id $cover.Id
        Start-Sleep 4
        $after = & $showing
        Write-Host "      wallpapers showing: $before before, $during with the window, $after after; in front now: $([Win]::Front())"
        Check 'pauses behind a maximized window and resumes' ($during -lt $before -and $after -eq $before)

        # One wallpaper of each kind. The video is recorded on the spot by the panel's own browser.
        $record = "new Promise(done => {
            const c = document.createElement('canvas'), g = c.getContext('2d'), parts = [];
            const rec = new MediaRecorder(c.captureStream(30), { mimeType: 'video/webm' });
            rec.ondataavailable = e => parts.push(e.data);
            rec.onstop = async () => { let s = ''; for (const b of new Uint8Array(await new Blob(parts).arrayBuffer())) s += String.fromCharCode(b); done(btoa(s)); };
            rec.start(); let f = 0;
            const t = setInterval(() => { g.fillStyle = 'hsl(' + f * 10 + ',80%,50%)'; g.fillRect(0, 0, 300, 150); if (++f > 40) { clearInterval(t); rec.stop(); } }, 33);
        })"
        [IO.File]::WriteAllBytes("$dir\wallpapers\check video.webm", [Convert]::FromBase64String((Invoke-Page panel.html $record)))
        Copy-Item "$dir\wallpapers\koi-pond\preview.jpg" "$dir\wallpapers\check #1 picture.jpg"
        Check 'plays a video' (Test-Wallpaper 'check video.webm' player.html "new Promise(r => setTimeout(() => { const v = document.querySelector('video'); r(v.readyState >= 2 && !v.paused) }, 1000))")
        # A still picture is painted by gitwall itself, without a page.
        [void](Test-Wallpaper 'check #1 picture.jpg' panel.html '1')
        Check 'shows a picture' ([Win]::Frame() -gt 0)
        Check 'plays a web wallpaper' ((Test-Wallpaper 'koi-pond' koi-pond "document.querySelector('canvas').width") -gt 0)
        # gitwall loads a page that crashed again by itself: a new page takes its place.
        $before = @(Get-Pages koi-pond)
        if ($before) { Stop-Page $before[0]; Start-Sleep 5 }
        $after = @(Get-Pages koi-pond)
        Check 'loads a web wallpaper again after its page crashes' ($before -and $after.Count -eq $before.Count -and $after.id -notcontains $before[0].id)
        # WebView2 keeps the page's crash dump in gitwall's browser profile and sends no report: in
        # its crash database's settings.dat, uploads are off (bit 0 of byte 8) and none was tried
        # (the time of the last try, from byte 16, is 0).
        $crashpad = "$data\WebView2-offline\EBWebView\Crashpad"
        $dumps = @(Get-ChildItem "$crashpad\reports" -Filter *.dmp -ErrorAction SilentlyContinue)
        $db = if (Test-Path "$crashpad\settings.dat") { [IO.File]::ReadAllBytes("$crashpad\settings.dat") }
        $sends = $db.Length -lt 24 -or ($db[8] -band 1) -or [BitConverter]::ToInt64($db, 16) -ne 0
        Write-Host "      crash dumps: $($dumps.Count), uploads on or tried: $sends"
        Check 'keeps the crash dump on this PC' ($dumps.Count -gt 0 -and -not $sends)
        # gitwall draws the calendar over the page in a window of its own: the page never gets the events.
        [void](Invoke-Page panel.html "send({cmd: 'opt', key: 'calendar', value: true}); 1")
        Start-Sleep 2
        $page = Invoke-Page koi-pond "JSON.stringify(window.__gw.o) + document.documentElement.outerHTML"
        Check 'draws the calendar over a web wallpaper, out of its reach' ([Win]::CardsShowing() -and $page -and $page -notlike '*gitwall check event*')
        [void](Invoke-Page panel.html "send({cmd: 'opt', key: 'calendar', value: false}); 1")

        # Shader and scene wallpapers, drawn by gitwall itself: they should move, and stand still
        # while paused.
        [void](Test-Wallpaper 'check shader.wgsl' panel.html '1')
        $frames = 1..2 | ForEach-Object { [Win]::Frame(); Start-Sleep 1 }
        Check 'draws a shader wallpaper' ($frames[0] -gt 0 -and $frames[0] -ne $frames[1])
        [void](Invoke-Page panel.html "send({cmd: 'opt', key: 'paused', value: true}); 1")
        Start-Sleep 1
        $frames = 1..2 | ForEach-Object { [Win]::Frame(); Start-Sleep 1 }
        [void](Invoke-Page panel.html "send({cmd: 'opt', key: 'paused', value: false}); 1")
        Check 'stops drawing it while paused' ($frames[0] -gt 0 -and $frames[0] -eq $frames[1])
        # The check looks at the top left corner of each wallpaper (see Frame), so the light moves there.
        $scene = "$dir\wallpapers\check-scene"
        New-Item $scene -ItemType Directory | Out-Null
        Set-Content "$scene\scene.json" '{ "size": [1920, 1080], "layers": [ { "gradient": ["#040817", "#243659"], "x": 960, "y": 540, "width": 1920, "height": 1080 }, { "image": "glow", "x": 200, "y": 180, "width": 300, "height": 300, "blend": "add", "animate": { "x": [[0, 160], [4, 440], [8, 160]] } } ] }'
        [void](Test-Wallpaper 'check-scene' panel.html '1')
        $frames = 1..2 | ForEach-Object { [Win]::Frame(); Start-Sleep 1 }
        Check 'draws a scene wallpaper' ($frames[0] -gt 0 -and $frames[0] -ne $frames[1])

        # Live data: system readings, and a silent song played through Windows' media controls.
        # Gives up after 10 seconds rather than waiting for ever.
        $reading = "new Promise(r => { setTimeout(() => r(false), 10000); const f = livelySystemInformation; livelySystemInformation = j => { f(j); r(JSON.parse(j).TotalRam > 0) } })"
        Check 'feeds live system readings to Inside the Machine' (Test-Wallpaper 'inside-the-machine' inside-the-machine $reading)
        Set-Content "$dir\song.ps1" @"
`$null = [Windows.Media.Playback.MediaPlayer, Windows.Media, ContentType = WindowsRuntime]
`$null = [Windows.Media.Core.MediaSource, Windows.Media.Core, ContentType = WindowsRuntime]
`$null = [Windows.Media.Playback.MediaPlaybackItem, Windows.Media.Playback, ContentType = WindowsRuntime]
`$f = [IO.File]::Create('$dir\song.wav'); `$w = New-Object IO.BinaryWriter `$f; `$n = 8000 * 60
`$w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); `$w.Write([int](36 + `$n * 2)); `$w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt '))
`$w.Write([int]16); `$w.Write([int16]1); `$w.Write([int16]1); `$w.Write([int]8000); `$w.Write([int]16000); `$w.Write([int16]2); `$w.Write([int16]16)
`$w.Write([Text.Encoding]::ASCII.GetBytes('data')); `$w.Write([int](`$n * 2)); `$w.Write((New-Object byte[] (`$n * 2))); `$w.Close()
`$item = New-Object Windows.Media.Playback.MediaPlaybackItem ([Windows.Media.Core.MediaSource]::CreateFromUri([Uri]'$dir\song.wav'))
`$d = `$item.GetDisplayProperties(); `$d.Type = 'Music'; `$d.MusicProperties.Title = 'gitwall check'; `$d.MusicProperties.Artist = 'silence'
`$item.ApplyDisplayProperties(`$d)
`$p = New-Object Windows.Media.Playback.MediaPlayer; `$p.Volume = 0; `$p.Source = `$item; `$p.Play(); Start-Sleep 20; `$p.Dispose()
"@
        $hook = "livelyCurrentTrack = (f => j => { f(j); const d = JSON.parse(j); if (d && d.Title === 'gitwall check' && d.IsPlaying) window.heard = true })(livelyCurrentTrack); 1"
        [void](Test-Wallpaper 'vinyl' vinyl $hook)
        $song = Start-Process powershell -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$dir\song.ps1" -WindowStyle Hidden -PassThru
        Start-Sleep 6
        Check 'shows the song Windows is playing on Vinyl' ((Invoke-Page vinyl 'window.heard === true') -eq $true)
        Stop-Process -Id $song.Id -ErrorAction SilentlyContinue

        # An added wallpaper that asks for live data runs without it while gitwall asks, and gets
        # it once its switch in the panel is on.
        $feeds = "$dir\wallpapers\check-feeds"
        New-Item $feeds -ItemType Directory | Out-Null
        Set-Content "$feeds\LivelyInfo.json" '{ "Title": "check feeds", "Arguments": "--system-information" }'
        Set-Content "$feeds\index.html" '<script>window.calls = 0; window.livelySystemInformation = () => window.calls++</script>'
        # The question opens at once; answer it as soon as it shows, with Esc's answer.
        [void](Invoke-Page panel.html "send({cmd: 'ready'}); send({cmd: 'set', display: '*', id: 'check-feeds'}); 1")
        $asked = $false
        foreach ($wait in 1..20) { if ([Win]::Dismiss()) { $asked = $true; break }; Start-Sleep -Milliseconds 500 }
        Start-Sleep 3
        $before = Invoke-Page check-feeds 'new Promise(r => setTimeout(() => r(window.calls), 3000))'
        [void](Invoke-Page panel.html "send({cmd: 'grant', id: 'check-feeds', key: 'system', value: true}); 1")
        Start-Sleep 4
        $after = Invoke-Page check-feeds 'window.calls'
        Write-Host "      readings: $before before allowing, $after after; asked: $asked"
        Check 'asks before an added wallpaper gets live data' ($asked -and $before -eq 0 -and $after -gt 0)

        # An added web wallpaper runs offline: it reaches neither the internet nor a server on
        # this PC, and gets no WebRTC connection, until its switch for the internet is on.
        $server = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, 0)
        $server.Start()
        $local = "127.0.0.1:$($server.LocalEndpoint.Port)"
        New-Item "$dir\wallpapers\check-net" -ItemType Directory | Out-Null
        Set-Content "$dir\wallpapers\check-net\index.html" '<title>check net</title>'
        $probe = "new Promise(done => {
            fetch('http://$local/fetch', { mode: 'no-cors' }).catch(() => {});
            new WebSocket('ws://$local/socket');
            new Image().src = 'http://$local/image';
            navigator.sendBeacon('http://$local/beacon', 'check');
            const rtc = new RTCPeerConnection({ iceServers: [{ urls: 'stun:$local' }] }); let candidates = 0;
            rtc.onicecandidate = e => { if (e.candidate) candidates++ };
            rtc.createDataChannel('check');
            rtc.createOffer().then(o => rtc.setLocalDescription(o));
            const internet = fetch('https://example.com/', { mode: 'no-cors', signal: AbortSignal.timeout(10000) }).then(() => true, () => false);
            Promise.all([internet, new Promise(r => setTimeout(r, 4000))]).then(([online]) => done(online + ',' + candidates));
        })"
        $offline = (Test-Wallpaper 'check-net' check-net $probe) -split ','
        $reached = $server.Pending()
        [void](Invoke-Page panel.html "send({cmd: 'grant', id: 'check-net', key: 'internet', value: true}); 1")
        Start-Sleep 4
        $online = (Invoke-Page check-net $probe) -split ','
        Check 'keeps a wallpaper with the internet off this PC' (-not (Read-Requests $server))
        # A dialog would hang this line until someone closes it.
        Check 'shows no script dialogs' ((Invoke-Page check-net "confirm('gitwall check')") -eq $false)
        $server.Stop()
        Write-Host "      offline: internet $($offline[0]), WebRTC candidates $($offline[1]), reached this PC $reached; allowed: internet $($online[0]), WebRTC candidates $($online[1])"
        Check 'keeps an added wallpaper offline until it may use the internet' ($offline[0] -eq 'false' -and $offline[1] -eq '0' -and -not $reached -and $online[0] -eq 'true')

        # Hidden for long, a shader gives back the graphics card's memory, and starts again once
        # it can be seen. The window covers the main display, so the shader goes there and the
        # other displays show a picture, which needs no graphics card.
        Add-Type -AssemblyName System.Windows.Forms
        $main = [Windows.Forms.Screen]::PrimaryScreen.DeviceName.Replace('\', '\\')
        [void](Invoke-Page panel.html "send({cmd: 'set', display: '*', id: 'check #1 picture.jpg'}); send({cmd: 'set', display: '$main', id: 'check shader.wgsl'}); 1")
        Start-Sleep 4
        $app.Refresh()
        $drawing = $app.PrivateMemorySize64
        $cover = Start-Process powershell -ArgumentList '-NoProfile', '-WindowStyle', 'Hidden', '-EncodedCommand', $form -PassThru
        Start-Sleep 36
        $app.Refresh()
        $hidden = $app.PrivateMemorySize64
        Stop-Process -Id $cover.Id
        Start-Sleep 4
        $frames = 1..2 | ForEach-Object { [Win]::Frame(); Start-Sleep 1 }
        Write-Host ("      memory: {0} MB drawing, {1} MB hidden" -f [int]($drawing / 1MB), [int]($hidden / 1MB))
        # The graphics driver keeps some of its memory until gitwall quits, so look for a drop.
        $freed = $drawing - $hidden -gt 10MB
        Check 'frees the graphics card behind a maximized window, then draws again' ($freed -and $frames[0] -gt 0 -and $frames[0] -ne $frames[1])
    }
    Set-Content "$dir\wallpapers\example.com.url" "[InternetShortcut]`nURL=https://example.com"
    # A website loads only once allowed. Don't allow keeps it out; choosing it again asks again.
    $choose = "send({cmd: 'ready'}); send({cmd: 'set', display: '*', id: 'example.com.url'}); 1"
    [void](Invoke-Page panel.html $choose)
    $asked = $false
    foreach ($wait in 1..20) { if ([Win]::Dismiss()) { $asked = $true; break }; Start-Sleep -Milliseconds 500 }
    Start-Sleep 3
    Check 'asks before a website loads' ($asked -and -not (Get-Pages example.com))
    [void](Invoke-Page panel.html $choose)
    $asked = $false
    foreach ($wait in 1..20) { if ([Win]::Allow()) { $asked = $true; break }; Start-Sleep -Milliseconds 500 }
    Start-Sleep 5
    Check 'opens an allowed website (needs internet)' ($asked -and (Invoke-Page example.com 'document.title') -like '*Example*')
    $server = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, 0)
    $server.Start()
    $local = "127.0.0.1:$($server.LocalEndpoint.Port)"
    [void](Invoke-Page example.com "fetch('http://$local/', { mode: 'no-cors' }).catch(() => {}); new WebSocket('ws://$local/'); new Image().src = 'http://$local/image'; new Promise(r => setTimeout(r, 4000))")
    Check 'keeps a website off this PC' (-not (Read-Requests $server))
    $server.Stop()
    $switch = { param($on) [void](Invoke-Page panel.html "send({cmd: 'grant', id: 'example.com.url', key: 'internet', value: $on}); 1"); Start-Sleep 5 }
    & $switch 'false'
    $off = -not (Get-Pages example.com)
    & $switch 'true'
    Check 'turns a website off and on with its switch' ($off -and (Get-Pages example.com))

    [void](Invoke-Page panel.html "send({cmd: 'opt', key: 'fps', value: 60}); send({cmd: 'opt', key: 'clock', value: true}); 1")
    Start-Sleep 1
    Check 'quits cleanly' (Stop-Gitwall $app)
    Check 'removes its wallpaper windows' ([Win]::Hosts().Count -eq 0)
    $app = Start-Gitwall
    $kept = Invoke-Page panel.html "[document.getElementById('clock').checked, document.getElementById('fps').value].join()"
    Check 'keeps its settings and wallpaper after a restart' ($kept -eq 'true,60' -and (Invoke-Page example.com 'document.title'))
    if ($dumps) { Check 'deletes crash dumps when it starts' (-not (Test-Path $dumps[0].FullName)) }

    # A wallpaper gitwall was still loading when it stopped, as if it had crashed gitwall, is left
    # out at the next start until it is chosen again.
    [void](Test-Wallpaper 'koi-pond' panel.html '1')
    [void](Stop-Gitwall $app)
    New-Item "$data\loading" -ItemType Directory -Force | Out-Null
    [IO.File]::WriteAllText("$data\loading\check", 'koi-pond')
    $app = Start-Gitwall
    $left = (Get-Content "$dir\gitwall-log.txt") -like 'problem: koi-pond is left out: gitwall stopped while loading it*'
    $none = -not (Get-Pages koi-pond)
    $again = (Test-Wallpaper 'koi-pond' koi-pond "document.querySelector('canvas').width") -gt 0
    Check 'leaves out a wallpaper that stopped gitwall while loading, until chosen again' ($left -and $none -and $again)

    # Remove gitwall from the PC as the panel's button does once confirmed, with a desktop shortcut
    # and the start with Windows to remove too. A second copy deletes the data once gitwall quits.
    Assert-TestFolder
    [void](Invoke-Page panel.html "send({cmd: 'desktopShortcut'}); send({cmd: 'opt', key: 'autostart', value: true}); 1")
    Start-Sleep 1
    $made = (Test-Path $desktopLink) -and (Get-ItemProperty $run -ErrorAction SilentlyContinue).gitwall
    try { [void](Invoke-Page panel.html "send({cmd: 'remove'}); 1") } catch {}
    $quit = $app.WaitForExit(10000)
    Get-Process gitwall -ErrorAction SilentlyContinue | Wait-Process -Timeout 30 -ErrorAction SilentlyContinue
    $traces = (Test-Path $link) -or (Test-Path $desktopLink) -or (Get-ItemProperty $run -ErrorAction SilentlyContinue).gitwall -or (Test-Path $data)
    Check 'removes itself from the PC when asked' ($made -and $quit -and -not $traces)
} finally {
    if ($shell) { $shell.UndoMinimizeAll() }
    if (-not $app.HasExited) { [void](Stop-Gitwall $app) }
    Check 'leaves an installed gitwall as it was' (((Get-Installed) -join "`n") -eq $installed)
    Remove-Item $base, $testKey -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host $(if ($failed) { "$failed check(s) failed" } elseif ($skipped) { 'All other checks passed. Run it again while signed in for the skipped ones.' } else { 'All checks passed. Now go through the rest of TESTING.md.' })
exit $failed
