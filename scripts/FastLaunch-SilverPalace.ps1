[CmdletBinding()]
param(
    [string]$GameDir = "",
    [string]$LauncherExe = "",
    [string]$LogFile = "",
    [switch]$Elevated
)

$ErrorActionPreference = "Continue"

# Auto-detect GameDir if invoked standalone without arguments
if ([string]::IsNullOrWhiteSpace($GameDir)) {
    foreach ($drive in @('C','D','E','F','G','H')) {
        foreach ($sub in @('SilverPalaceLauncherGlobal\Silver Palace','Silver Palace','Games\Silver Palace')) {
            $cand = "${drive}:\$sub"
            if (Test-Path -LiteralPath (Join-Path $cand 'SilverPalace\Binaries\Win64\SilverPalaceClient-Win64-Shipping.exe')) {
                $GameDir = $cand
                break
            }
        }
        if ($GameDir) { break }
    }
}
$GameDir = $GameDir.Trim().Trim('"')

if ([string]::IsNullOrWhiteSpace($LauncherExe) -and $GameDir) {
    $parent = Split-Path -Parent $GameDir
    foreach ($cand in @(
        (Join-Path $parent 'Launcher.exe'),
        (Join-Path $parent 'SilverPalaceLauncherGlobal.exe')
    )) {
        if (Test-Path -LiteralPath $cand) { $LauncherExe = $cand; break }
    }
}
$LauncherExe = $LauncherExe.Trim().Trim('"')

if ([string]::IsNullOrWhiteSpace($LogFile)) {
    $LogFile = Join-Path (Join-Path $env:APPDATA 'SilverPalaceToolbox') 'FastLaunch.log'
}

# SilverPalaceLauncherGlobal.exe runs with requireAdministrator; elevate once if needed so UIA + SendInput bypass UIPI
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator
)
if (-not $isAdmin -and -not $Elevated) {
    $fwdArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Minimized', '-File', $PSCommandPath, '-Elevated')
    if ($GameDir)     { $fwdArgs += @('-GameDir', $GameDir) }
    if ($LauncherExe) { $fwdArgs += @('-LauncherExe', $LauncherExe) }
    if ($LogFile)     { $fwdArgs += @('-LogFile', $LogFile) }
    try {
        Start-Process -FilePath 'powershell.exe' -Verb RunAs -WindowStyle Minimized -ArgumentList $fwdArgs
        exit 0
    } catch {
        # User declined UAC; continue best-effort
    }
}

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$logDir = Split-Path -Parent $LogFile
if ($logDir -and -not (Test-Path -LiteralPath $logDir)) {
    New-Item -ItemType Directory -Path $logDir -Force -ErrorAction SilentlyContinue | Out-Null
}
function Log-Step([string]$msg) {
    $line = ("[{0:N2}s] {1}" -f $sw.Elapsed.TotalSeconds, $msg)
    Add-Content -LiteralPath $LogFile -Value $line -ErrorAction SilentlyContinue
}
Set-Content -LiteralPath $LogFile -Value ("=== FastLaunch Silver Palace ({0}) ===" -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss')) -ErrorAction SilentlyContinue
Log-Step "GameDir=$GameDir | LauncherExe=$LauncherExe | Admin=$isAdmin"

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

Add-Type -ReferencedAssemblies System.Drawing @"
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;

public class FastLaunchNative {
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr dpiContext);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint uFlags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int nIndex);
    [DllImport("user32.dll", SetLastError = true)] public static extern uint SendInput(uint nInputs, INPUT[] pInputs, int cbSize);

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    [StructLayout(LayoutKind.Sequential)]
    public struct MOUSEINPUT {
        public int dx;
        public int dy;
        public uint mouseData;
        public uint dwFlags;
        public uint time;
        public IntPtr dwExtraInfo;
    }

    [StructLayout(LayoutKind.Explicit)]
    public struct INPUTUNION {
        [FieldOffset(0)] public MOUSEINPUT mi;
        [FieldOffset(0)] public long pad1;
        [FieldOffset(8)] public long pad2;
        [FieldOffset(16)] public long pad3;
        [FieldOffset(24)] public long pad4;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct INPUT {
        public uint type;
        public INPUTUNION u;
    }

    public static void EnableDpiAwareness() {
        try {
            if (!SetProcessDpiAwarenessContext(new IntPtr(-4))) SetProcessDPIAware();
        } catch {
            try { SetProcessDPIAware(); } catch {}
        }
    }

    public static void BringToFront(IntPtr hWnd) {
        if (hWnd == IntPtr.Zero) return;
        ShowWindowAsync(hWnd, 9);
        SetWindowPos(hWnd, new IntPtr(-1), 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040 | 0x4000);
        SetForegroundWindow(hWnd);
        System.Threading.Thread.Sleep(120);
        SetWindowPos(hWnd, new IntPtr(-2), 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040 | 0x4000);
    }

    public static void ClickScreen(int x, int y) {
        int sw = Math.Max(1, GetSystemMetrics(0));
        int sh = Math.Max(1, GetSystemMetrics(1));
        int ax = (int)Math.Round(x * 65535.0 / Math.Max(1, sw - 1));
        int ay = (int)Math.Round(y * 65535.0 / Math.Max(1, sh - 1));

        INPUT[] move = new INPUT[1];
        move[0].type = 0;
        move[0].u.mi.dx = ax;
        move[0].u.mi.dy = ay;
        move[0].u.mi.dwFlags = 0x0001 | 0x8000; // MOVE | ABSOLUTE
        SendInput(1, move, Marshal.SizeOf(typeof(INPUT)));
        System.Threading.Thread.Sleep(45);

        INPUT[] down = new INPUT[1];
        down[0].type = 0;
        down[0].u.mi.dx = ax;
        down[0].u.mi.dy = ay;
        down[0].u.mi.dwFlags = 0x0002 | 0x8000; // LEFTDOWN | ABSOLUTE
        SendInput(1, down, Marshal.SizeOf(typeof(INPUT)));
        System.Threading.Thread.Sleep(55);

        INPUT[] up = new INPUT[1];
        up[0].type = 0;
        up[0].u.mi.dx = ax;
        up[0].u.mi.dy = ay;
        up[0].u.mi.dwFlags = 0x0004 | 0x8000; // LEFTUP | ABSOLUTE
        SendInput(1, up, Marshal.SizeOf(typeof(INPUT)));
    }

    public static bool IsTitleScreenBlue(IntPtr hWnd, out double swirlBR, out double leftBR) {
        swirlBR = 0; leftBR = 0;
        RECT r;
        if (!GetWindowRect(hWnd, out r)) return false;
        int w = r.Right - r.Left;
        int h = r.Bottom - r.Top;
        if (w < 640 || h < 480) return false;

        // Region 1: Swirl above logo (28-72% W, 18-38% H)
        int x1 = r.Left + (int)(w * 0.28), y1 = r.Top + (int)(h * 0.18);
        int w1 = Math.Max(16, (int)(w * 0.44)), h1 = Math.Max(16, (int)(h * 0.20));
        // Region 2: Deep blue left backdrop (10-35% W, 35-55% H)
        int x2 = r.Left + (int)(w * 0.10), y2 = r.Top + (int)(h * 0.35);
        int w2 = Math.Max(16, (int)(w * 0.25)), h2 = Math.Max(16, (int)(h * 0.20));

        double b1 = 0, r1 = 0, b2 = 0, r2 = 0;
        using (Bitmap bmp = new Bitmap(w1, h1, PixelFormat.Format32bppArgb)) {
            using (Graphics g = Graphics.FromImage(bmp)) { g.CopyFromScreen(x1, y1, 0, 0, new Size(w1, h1)); }
            int n = 0;
            for (int y = 0; y < h1; y += Math.Max(4, h1 / 12)) {
                for (int x = 0; x < w1; x += Math.Max(4, w1 / 16)) {
                    Color c = bmp.GetPixel(x, y);
                    r1 += c.R; b1 += c.B; n++;
                }
            }
            if (n > 0) { r1 /= n; b1 /= n; }
        }
        using (Bitmap bmp = new Bitmap(w2, h2, PixelFormat.Format32bppArgb)) {
            using (Graphics g = Graphics.FromImage(bmp)) { g.CopyFromScreen(x2, y2, 0, 0, new Size(w2, h2)); }
            int n = 0;
            for (int y = 0; y < h2; y += Math.Max(4, h2 / 12)) {
                for (int x = 0; x < w2; x += Math.Max(4, w2 / 16)) {
                    Color c = bmp.GetPixel(x, y);
                    r2 += c.R; b2 += c.B; n++;
                }
            }
            if (n > 0) { r2 /= n; b2 /= n; }
        }
        swirlBR = b1 - r1;
        leftBR = b2 - r2;
        return (b1 > 115.0 && swirlBR > 55.0 && b2 > 95.0 && leftBR > 65.0);
    }
}
"@

[FastLaunchNative]::EnableDpiAwareness()
Log-Step "DPI awareness enabled"

# Quick cleanup of stale UE backup logs (fast, non-blocking)
if ($GameDir) {
    $ueLogs = Join-Path $GameDir 'SilverPalace\Saved\Logs'
    if (Test-Path -LiteralPath $ueLogs) {
        Get-ChildItem -LiteralPath $ueLogs -Filter '*-backup-*.log' -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
    }
}

# If game is already running, just bring it to front
$existing = Get-Process -Name 'SilverPalaceClient-Win64-Shipping' -ErrorAction SilentlyContinue | Select-Object -First 1
if ($existing -and $existing.MainWindowHandle -ne 0) {
    [FastLaunchNative]::BringToFront($existing.MainWindowHandle)
    Log-Step "Game already running (PID $($existing.Id)); focused"
    exit 0
}

function Find-LauncherProc {
    foreach ($name in @('SilverPalaceLauncherGlobal', 'SilverPalaceLauncher', 'Launcher')) {
        $p = Get-Process -Name $name -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
        if ($p) { return $p }
    }
    return $null
}

# Start or focus official Launcher
$lProc = Find-LauncherProc
if (-not $lProc) {
    if ($LauncherExe -and (Test-Path -LiteralPath $LauncherExe)) {
        Log-Step "Launching $LauncherExe"
        Start-Process -FilePath $LauncherExe -WorkingDirectory (Split-Path -Parent $LauncherExe)
    }
    for ($i = 0; $i -lt 60; $i++) {
        Start-Sleep -Milliseconds 300
        $lProc = Find-LauncherProc
        if ($lProc) { break }
    }
    Start-Sleep -Milliseconds 900
}
if (-not $lProc) { Log-Step "ERROR: Official launcher window not found"; exit 1 }
Log-Step "Launcher window ready ($($lProc.ProcessName), PID $($lProc.Id))"

function Click-LauncherStart($launcherProc) {
    [FastLaunchNative]::BringToFront($launcherProc.MainWindowHandle)
    Start-Sleep -Milliseconds 250
    for ($try = 0; $try -lt 20; $try++) {
        try {
            $root = [System.Windows.Automation.AutomationElement]::FromHandle($launcherProc.MainWindowHandle)
            if ($root) {
                $all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
                foreach ($el in $all) {
                    $nm = $el.Current.Name
                    if ($nm -and ($nm -match '^(Start Game|Play|Chơi|Bắt đầu|Launch|开始游戏)$' -or $nm -match 'Start Game|开始游戏')) {
                        $rect = $el.Current.BoundingRectangle
                        if (-not $rect.IsEmpty -and $rect.Width -gt 40 -and $rect.Height -gt 20) {
                            $cx = [int][Math]::Round($rect.Left + ($rect.Width / 2.0))
                            $cy = [int][Math]::Round($rect.Top + ($rect.Height / 2.0))
                            [FastLaunchNative]::ClickScreen($cx, $cy)
                            Log-Step "Clicked Launcher '$nm' via native UIA at ($cx,$cy)"
                            return $true
                        }
                    }
                }
            }
        } catch {}
        Start-Sleep -Milliseconds 300
    }
    return $false
}

# Launch with built-in Detours startup-deadlock auto-recovery (up to 2 attempts)
$gp = $null
for ($launchAttempt = 1; $launchAttempt -le 2; $launchAttempt++) {
    if (-not (Click-LauncherStart $lProc)) {
        Log-Step "ERROR: Could not click Start Game (attempt $launchAttempt)"
        exit 1
    }
    $spawnSw = $null
    $lastCpu = -1.0
    $stallTicks = 0
    $deadlocked = $false
    for ($i = 0; $i -lt 100; $i++) {
        $gp = Get-Process -Name 'SilverPalaceClient-Win64-Shipping' -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($gp) {
            if (-not $spawnSw) {
                $spawnSw = [System.Diagnostics.Stopwatch]::StartNew()
                Log-Step "Game spawned (PID $($gp.Id), attempt $launchAttempt)"
            }
            if ($gp.MainWindowHandle -ne 0) {
                Log-Step "Game window created (HWND $($gp.MainWindowHandle))"
                break
            }
            # Detect startup hook deadlock: no window + CPU frozen for 3.5s after 9s of spawn
            if ($spawnSw.Elapsed.TotalSeconds -ge 9.0) {
                $curCpu = [double]$gp.CPU
                if ($lastCpu -ge 0 -and ($curCpu - $lastCpu) -lt 0.03) {
                    $stallTicks++
                    if ($stallTicks -ge 10) {
                        Log-Step "WARN: Detected startup hook deadlock (PID $($gp.Id), CPU stuck at $([math]::Round($curCpu,2))s) -> auto-retrying!"
                        try { Stop-Process -Id $gp.Id -Force -ErrorAction SilentlyContinue } catch {}
                        Start-Sleep -Seconds 2
                        $gp = $null
                        $deadlocked = $true
                        break
                    }
                } else {
                    $stallTicks = 0
                }
                $lastCpu = $curCpu
            }
        }
        Start-Sleep -Milliseconds 350
    }
    if ($gp -and $gp.MainWindowHandle -ne 0) { break }
    if (-not $deadlocked) { break }
}
if (-not $gp -or $gp.MainWindowHandle -eq 0) { Log-Step "ERROR: Game window did not appear"; exit 1 }

# Boost CPU priority safely AFTER D3D12/slInit/Detours hooks are complete
try { $gp.PriorityClass = 'AboveNormal'; Log-Step "CPU priority set to AboveNormal" } catch {}

# Minimize Launcher immediately to free CEF GPU/compositor overhead
if ($lProc -and $lProc.MainWindowHandle -ne 0) {
    [FastLaunchNative]::ShowWindowAsync($lProc.MainWindowHandle, 6) | Out-Null
}
[FastLaunchNative]::BringToFront($gp.MainWindowHandle)

# Poll for title screen blue swirl (2 consecutive frames -> stable), then auto-click CLICK TO START
$clickedTitle = $false
$swirlBR = 0.0; $leftBR = 0.0
$blueHits = 0
for ($i = 0; $i -lt 120; $i++) {
    $gp.Refresh()
    if ($gp.HasExited) { Log-Step "Game exited early"; exit 1 }
    if ([FastLaunchNative]::IsTitleScreenBlue($gp.MainWindowHandle, [ref]$swirlBR, [ref]$leftBR)) {
        $blueHits++
        if ($blueHits -ge 2) {
            Log-Step ("Title screen ready (swirl B-R={0:N1}, left B-R={1:N1})" -f $swirlBR, $leftBR)
            Start-Sleep -Milliseconds 1200
            [FastLaunchNative]::BringToFront($gp.MainWindowHandle)
            $rect = New-Object FastLaunchNative+RECT
            [FastLaunchNative]::GetWindowRect($gp.MainWindowHandle, [ref]$rect) | Out-Null
            $w = $rect.Right - $rect.Left
            $h = $rect.Bottom - $rect.Top
            # CLICK TO START is centered at (50% W, 68.7% H), safely above server selector (78.5% H)
            $tx = $rect.Left + [int]($w * 0.50)
            $ty = $rect.Top + [int]($h * 0.687)

            for ($attempt = 1; $attempt -le 6; $attempt++) {
                [FastLaunchNative]::ClickScreen($tx, $ty)
                Log-Step "Auto-clicked CLICK TO START (attempt $attempt) at ($tx,$ty) [win ${w}x${h}]"
                $leftTitle = $false
                for ($c = 0; $c -lt 6; $c++) {
                    Start-Sleep -Milliseconds 350
                    if (-not [FastLaunchNative]::IsTitleScreenBlue($gp.MainWindowHandle, [ref]$swirlBR, [ref]$leftBR)) {
                        $leftTitle = $true
                        break
                    }
                }
                if ($leftTitle) {
                    $clickedTitle = $true
                    Log-Step "Title screen transitioned -> loading 3D world!"
                    break
                }
            }
            break
        }
    } else {
        $blueHits = 0
    }
    Start-Sleep -Milliseconds 350
}

if ($clickedTitle) {
    Log-Step "FastLaunch done (entering 3D world)"
}
