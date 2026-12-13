//! Local fork patch: 使用实际 DirectComposition 对象验证裁剪尺寸及设备恢复生命周期。

use std::sync::{Arc, atomic::AtomicBool};

use super::{CornerClipGeometry, D3D11Renderer};
use crate::{FontRenderingParams, directx_devices::DirectXDevices};
use gpui::{DevicePixels, size};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, IsWindow, IsWindowVisible, WS_EX_NOREDIRECTIONBITMAP,
            WS_POPUP,
        },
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
                w!("GPUI D3D11 合成圆角隐藏测试"),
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
}

impl Drop for NativeWindow {
    fn drop(&mut self) {
        if unsafe { IsWindow(Some(self.hwnd)) }.as_bool() {
            unsafe { DestroyWindow(self.hwnd).unwrap() };
        }
    }
}

struct NativeRenderer {
    _window: NativeWindow,
    renderer: D3D11Renderer,
    devices: DirectXDevices,
}

impl NativeRenderer {
    fn new() -> Self {
        let window = NativeWindow::new();
        let devices = DirectXDevices::new().unwrap();
        let font_params = FontRenderingParams {
            gamma_ratios: [0.0; 4],
            grayscale_enhanced_contrast: 1.0,
            subpixel_enhanced_contrast: 1.0,
            is_bgr: false,
        };
        let mut renderer = D3D11Renderer::new(
            window.hwnd,
            &devices,
            false,
            font_params,
            Arc::new(AtomicBool::new(false)),
        )
        .unwrap();
        renderer
            .try_resize(size(DevicePixels(64), DevicePixels(48)))
            .unwrap();
        Self {
            _window: window,
            renderer,
            devices,
        }
    }
}

fn committed_geometry(renderer: &D3D11Renderer) -> Option<CornerClipGeometry> {
    let composition = renderer.direct_composition.as_ref().unwrap();
    assert!(!composition.clip_dirty, "成功返回前必须提交合成事务");
    composition
        .corner_clip
        .as_ref()
        .map(|(_, geometry)| *geometry)
}

#[test]
fn native_corner_clip_tracks_resize_radius_and_device_recreation() {
    let mut native = NativeRenderer::new();
    assert_eq!(committed_geometry(&native.renderer), None);
    native.renderer.set_corner_radius(Some(8.0)).unwrap();
    assert_eq!(
        committed_geometry(&native.renderer),
        Some(CornerClipGeometry {
            width: 64.0,
            height: 48.0,
            radius: 8.0,
        })
    );

    native
        .renderer
        .try_resize(size(DevicePixels(101), DevicePixels(61)))
        .unwrap();
    assert_eq!(
        committed_geometry(&native.renderer),
        Some(CornerClipGeometry {
            width: 101.0,
            height: 61.0,
            radius: 8.0,
        })
    );

    // DPI 改变只更新物理半径，最大化改为矩形；清除 clip 后还能恢复。
    for radius in [Some(10.0), Some(0.0), None, Some(8.0)] {
        native.renderer.set_corner_radius(radius).unwrap();
        let expected = radius.map(|radius| CornerClipGeometry {
            width: 101.0,
            height: 61.0,
            radius,
        });
        assert_eq!(committed_geometry(&native.renderer), expected);
        native.renderer.handle_device_lost(&native.devices).unwrap();
        assert_eq!(committed_geometry(&native.renderer), expected);
        assert_eq!(native.renderer.corner_radius, radius);
        assert!(native.renderer.use_direct_composition);
    }

    // 恢复重试可能从旧合成对象已经释放的状态开始，仍须保留能力和圆角。
    let expected = committed_geometry(&native.renderer);
    native.renderer.direct_composition.take();
    native.renderer.handle_device_lost(&native.devices).unwrap();
    assert_eq!(committed_geometry(&native.renderer), expected);
}

#[test]
fn tiny_client_bounds_clamp_the_clip_without_losing_the_requested_radius() {
    let mut native = NativeRenderer::new();
    native.renderer.set_corner_radius(Some(80.0)).unwrap();
    native
        .renderer
        .try_resize(size(DevicePixels(5), DevicePixels(3)))
        .unwrap();
    assert_eq!(
        committed_geometry(&native.renderer),
        Some(CornerClipGeometry {
            width: 5.0,
            height: 3.0,
            radius: 1.5,
        })
    );
    native
        .renderer
        .try_resize(size(DevicePixels(400), DevicePixels(300)))
        .unwrap();
    assert_eq!(
        committed_geometry(&native.renderer),
        Some(CornerClipGeometry {
            width: 400.0,
            height: 300.0,
            radius: 80.0,
        })
    );
}
