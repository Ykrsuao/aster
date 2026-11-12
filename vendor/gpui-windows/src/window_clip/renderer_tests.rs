//! Local fork patch: 使用实际 DirectComposition 对象验证裁剪的尺寸及设备生命周期。

use super::{CornerClipGeometry, DirectXRenderer};
use crate::window_clip::{set_window_corner_radius, tests::NativeRenderer};
use gpui::{DevicePixels, size};

fn committed_geometry(renderer: &DirectXRenderer) -> Option<CornerClipGeometry> {
    let composition = renderer.direct_composition.as_ref().unwrap();
    assert!(!composition.clip_dirty, "成功返回前必须提交合成事务");
    composition
        .corner_clip
        .as_ref()
        .map(|(_, geometry)| *geometry)
}

#[test]
fn native_corner_clip_tracks_resize_radius_and_device_recreation() {
    let native = NativeRenderer::new(false);
    let handle = native.window.handle();
    assert_eq!(committed_geometry(&native.renderer.borrow()), None);
    set_window_corner_radius(handle, Some(8.0)).unwrap();
    assert_eq!(
        committed_geometry(&native.renderer.borrow()),
        Some(CornerClipGeometry {
            width: 64.0,
            height: 48.0,
            radius: 8.0
        })
    );

    {
        let mut renderer = native.renderer.borrow_mut();
        renderer
            .resize(size(DevicePixels(101), DevicePixels(61)))
            .unwrap();
        assert_eq!(
            committed_geometry(&renderer),
            Some(CornerClipGeometry {
                width: 101.0,
                height: 61.0,
                radius: 8.0
            })
        );
    }
    // DPI 改变只更新物理半径，最大化改为矩形；清除 clip 后还能恢复。
    for radius in [Some(10.0), Some(0.0), None, Some(8.0)] {
        set_window_corner_radius(handle, radius).unwrap();
        let mut renderer = native.renderer.borrow_mut();
        let expected = radius.map(|radius| CornerClipGeometry {
            width: 101.0,
            height: 61.0,
            radius,
        });
        assert_eq!(committed_geometry(&renderer), expected);
        renderer.handle_device_lost(&native.devices).unwrap();
        assert_eq!(committed_geometry(&renderer), expected);
        assert_eq!(renderer.corner_radius, radius);
        assert!(renderer.use_direct_composition);
    }
    // 恢复重试可能从旧合成对象已经释放的状态开始，仍须保留能力和圆角。
    let mut renderer = native.renderer.borrow_mut();
    let expected = committed_geometry(&renderer);
    renderer.direct_composition.take();
    renderer.handle_device_lost(&native.devices).unwrap();
    assert_eq!(committed_geometry(&renderer), expected);
}

#[test]
fn tiny_client_bounds_clamp_the_clip_without_losing_the_requested_radius() {
    let native = NativeRenderer::new(false);
    set_window_corner_radius(native.window.handle(), Some(80.0)).unwrap();
    let mut renderer = native.renderer.borrow_mut();
    renderer
        .resize(size(DevicePixels(5), DevicePixels(3)))
        .unwrap();
    assert_eq!(
        committed_geometry(&renderer),
        Some(CornerClipGeometry {
            width: 5.0,
            height: 3.0,
            radius: 1.5
        })
    );
    renderer
        .resize(size(DevicePixels(400), DevicePixels(300)))
        .unwrap();
    assert_eq!(
        committed_geometry(&renderer),
        Some(CornerClipGeometry {
            width: 400.0,
            height: 300.0,
            radius: 80.0
        })
    );
}
