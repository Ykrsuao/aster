# 截图和悬停都要让窗口露出来，只撤销本次临时改变的窗口状态。
param(
  [Parameter(Mandatory)][IntPtr]$Handle,
  [Parameter(Mandatory)][scriptblock]$Action
)

$ErrorActionPreference = 'Stop'
if (-not ('AsterWindowState' -as [type])) {
  Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class AsterWindowState {
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowLongW(IntPtr h, int index);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int command);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
}
"@
}

$minimized = [AsterWindowState]::IsIconic($Handle)
$topmost = ([AsterWindowState]::GetWindowLongW($Handle, -20) -band 8) -ne 0  # WS_EX_TOPMOST
$raised = $false
try {
  if ($minimized) { [AsterWindowState]::ShowWindow($Handle, 9) | Out-Null }  # SW_RESTORE
  # 单独调用 SetForegroundWindow 可能仍被别的窗口遮住。保持原尺寸和位置。
  $raised = [AsterWindowState]::SetWindowPos($Handle, [IntPtr](-1), 0, 0, 0, 0, 0x0003)
  if (-not $raised) { throw '无法临时置顶 Aster 窗口' }
  [AsterWindowState]::SetForegroundWindow($Handle) | Out-Null
  & $Action
} finally {
  if ($raised -and -not $topmost) {
    if (-not [AsterWindowState]::SetWindowPos($Handle, [IntPtr](-2), 0, 0, 0, 0, 0x0003)) {
      Write-Warning '无法取消 Aster 窗口的临时置顶'
    }
  }
  if ($minimized) { [AsterWindowState]::ShowWindow($Handle, 6) | Out-Null }  # SW_MINIMIZE
}
