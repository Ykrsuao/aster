//! 主窗口与设置窗口共用外框装饰，页面布局不为投影预留空间。
//!
//! Windows 的原生投影没有透明度参数；独立的透传影窗只画轮廓，不改变 GPUI
//! 客户区、标题栏或弹层坐标。其他平台继续使用各自的原生装饰。

#[cfg(any(target_os = "windows", test))]
mod raster;
#[cfg(target_os = "windows")]
mod windows;

pub fn install(window: &gpui::Window, border: u32) {
    #[cfg(target_os = "windows")]
    if let Some(hwnd) = windows::hwnd(window) {
        if let Err(error) = windows::install(hwnd, border) {
            eprintln!("设置轻窗口投影失败，保留系统外框: {error}");
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (window, border);
}

/// 只在主题颜色变化时更新位图，不把本机句柄或投影生命周期放进页面状态。
pub fn set_border(window: &gpui::Window, border: u32) {
    #[cfg(target_os = "windows")]
    if let Some(hwnd) = windows::hwnd(window) {
        windows::set_border(hwnd, border);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (window, border);
}
