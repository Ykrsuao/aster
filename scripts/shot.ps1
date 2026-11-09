# 真机截图:把 ruohe 窗口置前,按窗口矩形裁切保存。
# 只做置前 + 截屏,不合成任何点击/键盘(不抢用户光标)。
#
# 产物写在 .local/visual-checks/shot.png(已 gitignore),供视觉验收时放大比对。
param(
  # 检查系统外边框与投影时，连同窗口周围的真实画面一起截取。
  [ValidateRange(0, 128)]
  [int]$Margin = 0,
  # 多窗口时可指定已观察到的 ruohe 窗口，避免截到主窗口。
  [long]$WindowHandle = 0
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
# 本文件必须存成 UTF-8 **带 BOM**:PowerShell 5.1 对无 BOM 的文件按 ANSI(GBK)解码,
# 中文注释会烂成能改变语法的字节 —— 上一版就是 C# 块里那两行中文注释被吃掉时连带
# 吞掉了下一行的 DwmGetWindowAttribute 声明,编出来的类少一个方法,报 MethodNotFound
# 后一路空指针,最后还打出 "saved 0x0" 的假成功。为此 C# 块里只留英文注释,中文全部
# 挪到 PowerShell 注释区;类名也带 RuoheShot 前缀,免得短名 Win 撞上别处已加载的类型。
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class RuoheShotWin {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint processId);
  // Client rect + ClientToScreen is the exact area the app paints; see note at the call site.
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  // Prefer DWMWA_EXTENDED_FRAME_BOUNDS over GetWindowRect: see note above the call site.
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attr, out RECT r, int size);
  public struct RECT { public int Left, Top, Right, Bottom; }
  public struct POINT { public int X, Y; }
}
"@

if ($WindowHandle -ne 0) {
  $h = [IntPtr]$WindowHandle
  [uint32]$windowProcessId = 0
  [RuoheShotWin]::GetWindowThreadProcessId($h, [ref]$windowProcessId) | Out-Null
  $p = Get-Process -Id $windowProcessId -ErrorAction Stop
  if ($p.ProcessName -ne 'ruohe') { Write-Error "指定窗口不属于 ruohe"; exit 1 }
} else {
  $p = Get-Process ruohe -ErrorAction Stop | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
  if (-not $p) { Write-Error "找不到带窗口的 ruohe 进程"; exit 1 }
  $h = $p.MainWindowHandle
}

[RuoheShotWin]::ShowWindow($h, 9) | Out-Null   # SW_RESTORE
# 光靠 SetForegroundWindow 不够:后台进程(脚本、CI)调它常被 Windows 直接忽略,窗口仍压在
# 别人下面,而 CopyFromScreen 截的是屏幕像素 —— 结果把挡在上面的窗口拍进来,还可能把无关
# 内容一起带走。所以先临时 TOPMOST 把它抬到最上层,截完在 finally 里放回去。
$HWND_TOPMOST = [IntPtr](-1)
$HWND_NOTOPMOST = [IntPtr](-2)
$SWP_KEEP_GEOMETRY = 0x0003   # SWP_NOSIZE | SWP_NOMOVE
[RuoheShotWin]::SetWindowPos($h, $HWND_TOPMOST, 0, 0, 0, 0, $SWP_KEEP_GEOMETRY) | Out-Null
[RuoheShotWin]::SetForegroundWindow($h) | Out-Null
Start-Sleep -Milliseconds 900

# 取「应用真正画的那块」= 客户区。三种矩形实测差别:
#   GetWindowRect            含 DWM 不可见边框,比窗口大 16x8,截出黑边和桌面残影;
#   EXTENDED_FRAME_BOUNDS    贴屏上边界,但仍多含 1px 窗口边框 —— 1600x900 的窗口截成
#                            1602x901,最外一列/一行是窗口外的桌面像素。放大验收 13px
#                            图标时,那一列杂色极容易被读成「界面漏底」;
#   GetClientRect+ClientToScreen  正好是客户区,自绘窗控的无边框窗口下就是全部 UI。
# 所以优先客户区,拿不到才依次退回 DWM 扩展边界、GetWindowRect。
$cr = New-Object RuoheShotWin+RECT
$origin = New-Object RuoheShotWin+POINT
if ([RuoheShotWin]::GetClientRect($h, [ref]$cr) -and $cr.Right -gt 0 -and
    [RuoheShotWin]::ClientToScreen($h, [ref]$origin)) {
  $left = $origin.X; $top = $origin.Y; $w = $cr.Right; $hh = $cr.Bottom
} else {
  $r = New-Object RuoheShotWin+RECT
  if ([RuoheShotWin]::DwmGetWindowAttribute($h, 9, [ref]$r, 16) -ne 0) {   # 9 = EXTENDED_FRAME_BOUNDS
    [RuoheShotWin]::GetWindowRect($h, [ref]$r) | Out-Null
  }
  $left = $r.Left; $top = $r.Top; $w = $r.Right - $r.Left; $hh = $r.Bottom - $r.Top
}
# 拿不到矩形就直说,别继续截出一张 0x0 的坏图冒充成功
if ($w -le 0 -or $hh -le 0) { Write-Error "窗口矩形无效: ${w}x${hh}"; exit 1 }

if ($Margin -gt 0) {
  $screenBounds = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $captureRight = [Math]::Min($left + $w + $Margin, $screenBounds.Right)
  $captureBottom = [Math]::Min($top + $hh + $Margin, $screenBounds.Bottom)
  $left = [Math]::Max($left - $Margin, $screenBounds.Left)
  $top = [Math]::Max($top - $Margin, $screenBounds.Top)
  $w = $captureRight - $left
  $hh = $captureBottom - $top
}

# 产物集中保存,路径相对脚本定位,不依赖调用者的当前目录
$artifacts = Join-Path (Split-Path $PSScriptRoot -Parent) ".local/visual-checks"
New-Item -ItemType Directory -Path $artifacts -Force | Out-Null
$out = Join-Path $artifacts "shot.png"

try {
  $bmp = New-Object System.Drawing.Bitmap $w, $hh
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($left, $top, 0, 0, (New-Object System.Drawing.Size $w, $hh))
  $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
  Write-Output "saved $out  ${w}x${hh}"
} finally {
  # 置顶只是为了截这一张,不能留给用户一个赖在最上面的窗口
  [RuoheShotWin]::SetWindowPos($h, $HWND_NOTOPMOST, 0, 0, 0, 0, $SWP_KEEP_GEOMETRY) | Out-Null
}
