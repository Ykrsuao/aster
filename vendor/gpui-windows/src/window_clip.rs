//! Local fork patch: 通过当前 UI 线程登记的渲染器设置合成圆角，避免读取任意 HWND 的私有数据。

use std::{
    cell::RefCell,
    collections::HashMap,
    num::NonZeroIsize,
    rc::{Rc, Weak},
};

use anyhow::{Context, Result, ensure};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::IsWindow};

use crate::graphics::GraphicsRenderer;

thread_local! {
    static RENDERERS: RefCell<HashMap<isize, Weak<RefCell<GraphicsRenderer>>>> =
        RefCell::new(HashMap::new());
}

pub(crate) fn register_window_renderer(
    hwnd: HWND,
    renderer: &Rc<RefCell<GraphicsRenderer>>,
) {
    RENDERERS.with_borrow_mut(|renderers| {
        renderers.insert(hwnd.0 as isize, Rc::downgrade(renderer));
    });
}

pub(crate) fn unregister_window_renderer(hwnd: HWND) {
    RENDERERS.with_borrow_mut(|renderers| {
        renderers.remove(&(hwnd.0 as isize));
    });
}

/// Sets a soft client-area clip; the radius is measured in physical pixels.
///
/// `None` removes the clip and `Some(0.)` keeps a rectangular clip. The handle
/// must refer to a live GPUI window on the current UI thread with
/// DirectComposition enabled.
pub fn set_window_corner_radius(hwnd: NonZeroIsize, radius_px: Option<f32>) -> Result<()> {
    if let Some(radius) = radius_px {
        ensure!(
            radius.is_finite() && radius >= 0.0,
            "window corner radius must be finite and non-negative"
        );
    }

    let renderer = RENDERERS
        .with_borrow(|renderers| renderers.get(&hwnd.get()).and_then(Weak::upgrade))
        .context("window is not registered on this GPUI thread or has been destroyed")?;
    ensure!(
        unsafe { IsWindow(Some(HWND(hwnd.get() as *mut _))) }.as_bool(),
        "native window has been destroyed"
    );
    renderer
        .try_borrow_mut()
        .context("window renderer is busy and cannot update its corner clip")?
        .set_corner_radius(radius_px)
}

#[cfg(test)]
mod tests;
