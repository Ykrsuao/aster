//! Local fork patch: 在隐藏原生窗口上验证合成圆角入口的能力边界，不创建可见 UI。

use super::*;
use crate::{direct_write::system_font_rendering_params, graphics::GraphicsSession};
use gpui::{DevicePixels, size};
use windows::{
    Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, IsWindowVisible, WS_EX_NOREDIRECTIONBITMAP, WS_POPUP,
    },
    core::w,
};

struct NativeWindow {
    hwnd: HWND,
}

impl NativeWindow {
    fn new() -> Self {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                w!("STATIC"),
                w!("GPUI 合成圆角隐藏测试"),
                WS_POPUP,
                -1600,
                -800,
                64,
                48,
                None,
                None,
                None,
                None,
            )
            .unwrap()
        };
        assert!(!unsafe { IsWindowVisible(hwnd) }.as_bool());
        Self { hwnd }
    }

    fn handle(&self) -> NonZeroIsize {
        NonZeroIsize::new(self.hwnd.0 as isize).unwrap()
    }
}

impl Drop for NativeWindow {
    fn drop(&mut self) {
        unregister_window_renderer(self.hwnd);
        if unsafe { IsWindow(Some(self.hwnd)) }.as_bool() {
            unsafe { DestroyWindow(self.hwnd).unwrap() };
        }
    }
}

struct NativeRenderer {
    window: NativeWindow,
    renderer: Rc<RefCell<GraphicsRenderer>>,
    _session: GraphicsSession,
}

impl NativeRenderer {
    fn new(disable_composition: bool) -> Self {
        let window = NativeWindow::new();
        let session = GraphicsSession::new(disable_composition).unwrap();
        let renderer = Rc::new(RefCell::new(
            session
                .create_renderer(window.hwnd, system_font_rendering_params().into())
                .unwrap(),
        ));
        renderer
            .borrow_mut()
            .resize(size(DevicePixels(64), DevicePixels(48)));
        register_window_renderer(window.hwnd, &renderer);
        Self {
            window,
            renderer,
            _session: session,
        }
    }
}

#[test]
fn invalid_radius_and_foreign_windows_never_reach_userdata() {
    let window = NativeWindow::new();
    for radius in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0] {
        let error = set_window_corner_radius(window.handle(), Some(radius)).unwrap_err();
        assert!(error.to_string().contains("radius"));
    }
    for radius in [None, Some(0.0), Some(8.0)] {
        assert!(set_window_corner_radius(window.handle(), radius).is_err());
    }
    assert!(set_window_corner_radius(NonZeroIsize::new(-1).unwrap(), Some(8.0)).is_err());
}

#[test]
fn registered_windows_reject_other_threads_reentrant_borrows_and_destroyed_handles() {
    let native = NativeRenderer::new(false);
    let handle = native.window.handle();
    set_window_corner_radius(handle, Some(8.0)).unwrap();
    std::thread::spawn(move || {
        assert!(set_window_corner_radius(handle, Some(8.0)).is_err());
    })
    .join()
    .unwrap();
    {
        let _drawing = native.renderer.borrow_mut();
        assert!(set_window_corner_radius(handle, Some(10.0)).is_err());
    }
    set_window_corner_radius(handle, Some(10.0)).unwrap();

    unregister_window_renderer(native.window.hwnd);
    assert!(set_window_corner_radius(handle, Some(8.0)).is_err());
    register_window_renderer(native.window.hwnd, &native.renderer);
    // 原生窗口先销毁而渲染器仍存活时，也不能继续向旧 HWND 提交。
    unsafe { DestroyWindow(native.window.hwnd).unwrap() };
    assert!(set_window_corner_radius(handle, Some(8.0)).is_err());
}

#[test]
fn the_registry_does_not_keep_renderers_alive_and_requires_direct_composition() {
    let native = NativeRenderer::new(false);
    let handle = native.window.handle();
    let weak = Rc::downgrade(&native.renderer);
    drop(native.renderer);
    assert!(weak.upgrade().is_none());
    assert!(set_window_corner_radius(handle, Some(8.0)).is_err());

    let fallback = NativeRenderer::new(true);
    for radius in [None, Some(0.0), Some(8.0)] {
        let error = set_window_corner_radius(fallback.window.handle(), radius).unwrap_err();
        assert!(error.to_string().contains("DirectComposition"));
    }
}
