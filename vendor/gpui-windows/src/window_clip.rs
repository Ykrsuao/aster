//! Local fork patch: 用当前 UI 线程登记的渲染器设置合成圆角，不解引用外部 HWND 的 userdata。

use std::{
    cell::RefCell,
    collections::HashMap,
    num::NonZeroIsize,
    rc::{Rc, Weak},
};

use anyhow::{Context, Result, ensure};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::IsWindow};

use crate::DirectXRenderer;

thread_local! {
    static RENDERERS: RefCell<HashMap<isize, Weak<RefCell<DirectXRenderer>>>> =
        RefCell::new(HashMap::new());
}

pub(crate) fn register_window_renderer(hwnd: HWND, renderer: &Rc<RefCell<DirectXRenderer>>) {
    RENDERERS.with_borrow_mut(|renderers| {
        renderers.insert(hwnd.0 as isize, Rc::downgrade(renderer));
    });
}

pub(crate) fn unregister_window_renderer(hwnd: HWND) {
    RENDERERS.with_borrow_mut(|renderers| {
        renderers.remove(&(hwnd.0 as isize));
    });
}

/// 设置客户区的合成圆角，半径使用物理像素；`None` 清除裁剪，零半径保留矩形裁剪。
///
/// 只能用于当前线程仍然存活且启用了 DirectComposition 的 GPUI 窗口。
/// 错误线程、外部或已销毁窗口、无效半径及正在使用的渲染器都会返回错误。
pub fn set_window_corner_radius(hwnd: NonZeroIsize, radius_px: Option<f32>) -> Result<()> {
    if let Some(radius) = radius_px {
        ensure!(
            radius.is_finite() && radius >= 0.0,
            "窗口圆角半径必须是非负有限数"
        );
    }
    // 查找结束即释放表的借用；COM 调用可能进入嵌套窗口消息。
    let renderer = RENDERERS
        .with_borrow(|renderers| renderers.get(&hwnd.get()).and_then(Weak::upgrade))
        .context("窗口未登记于当前 GPUI 线程，或已经销毁")?;
    ensure!(
        unsafe { IsWindow(Some(HWND(hwnd.get() as *mut _))) }.as_bool(),
        "原生窗口已经销毁"
    );
    let result = renderer
        .try_borrow_mut()
        .context("窗口渲染器正在使用，无法更新合成圆角")?
        .set_corner_radius(radius_px);
    result
}

#[cfg(test)]
pub(crate) mod tests;
