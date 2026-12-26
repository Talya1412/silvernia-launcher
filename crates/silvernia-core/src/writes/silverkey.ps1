$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Threading;
public static class SilverKey {
  // INPUT has room for a MOUSEINPUT, eight bytes larger than KEYBDINPUT.
  [StructLayout(LayoutKind.Sequential)]
  struct Keyboard { public ushort vk, scan; public uint flags, time; public UIntPtr extra; }
  [StructLayout(LayoutKind.Sequential)]
  struct Input { public uint type; public Keyboard key; public uint pad1, pad2; }
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr hwnd);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hwnd);
  [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr hwnd, int cmd);
  [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
  [DllImport("user32.dll")] static extern uint MapVirtualKey(uint code, uint mode);
  [DllImport("user32.dll")] static extern uint SendInput(uint count, Input[] events, int size);
  static uint Owner(IntPtr window) {
    uint pid;
    GetWindowThreadProcessId(window, out pid);
    return pid;
  }
  static bool Busy(int key) {
    foreach (int k in new int[] {16,17,18,91,92,key}) if (GetAsyncKeyState(k) < 0) return true;
    return false;
  }
  public static string Press(IntPtr window, uint pid, uint toolbox, int key) {
    if (window == IntPtr.Zero || Owner(window) != pid) return "missing";
    if (Owner(GetForegroundWindow()) != toolbox || Busy(key)) return "busy";
    if (IsIconic(window)) { ShowWindowAsync(window,9); Thread.Sleep(140); }
    if (Owner(GetForegroundWindow()) != toolbox && GetForegroundWindow() != window) return "focus";
    SetForegroundWindow(window);
    Thread.Sleep(220);
    var scan = (ushort)MapVirtualKey((uint)key,0);
    if (scan == 0 || Busy(key)) return "busy";
    var input = new Input[] { new Input { type=1, key=new Keyboard { scan=scan, flags=8 } } };
    int size = Marshal.SizeOf(typeof(Input));
    if (GetForegroundWindow() != window || Owner(window) != pid) return "focus";
    if (SendInput(1,input,size) != 1) return "blocked";
    uint released=0;
    try { Thread.Sleep(65); }
    finally { input[0].key.flags=10; released=SendInput(1,input,size); }
    return released == 1 ? "sent" : "blocked";
  }
}
'@
$games = @(Get-Process -Name 'SilverPalaceClient-Win64-Shipping' -ErrorAction SilentlyContinue |
  Where-Object { $_.Path -eq $env:SP_GAME_PATH -and $_.MainWindowHandle -ne 0 })
if ($games.Count -ne 1) { 'missing'; exit 0 }
$game = $games[0]
[SilverKey]::Press($game.MainWindowHandle, $game.Id, [uint32]$env:SP_TOOLBOX_PID, [int]$env:SP_KEY)