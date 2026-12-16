//! 平台快照升级时，公开圆角入口和 D3D11 合成裁剪不能退回默认硬边。

use std::{fs, path::PathBuf};

fn source(path: &str) -> String {
    fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path))
        .unwrap_or_else(|error| panic!("读不到 {path}: {error}"))
        .replace("\r\n", "\n")
}

#[test]
fn platform_upgrade_preserves_soft_window_clipping_and_lifecycle_hooks() {
    let renderer = source("vendor/gpui-d3d11/src/directx_renderer.rs");
    for required in [
        "CreateTargetForHwnd(hwnd, true)",
        ".SetBorderMode(DCOMPOSITION_BORDER_MODE_SOFT)?;",
        "self.comp_visual.SetClip(&clip)?;",
        "composition.set_corner_clip(self.corner_radius, width, height)?;",
        "composition.set_corner_clip(self.corner_radius, self.width, self.height)?;",
        "pub fn set_corner_radius(&mut self, radius: Option<f32>) -> Result<()> {",
    ] {
        assert!(renderer.contains(required), "平台补丁缺少 {required}");
    }

    let api = source("vendor/gpui-windows/src/window_clip.rs");
    for required in [
        "pub fn set_window_corner_radius(hwnd: NonZeroIsize, radius_px: Option<f32>) -> Result<()> {",
        "Weak<RefCell<GraphicsRenderer>>",
        "radius.is_finite() && radius >= 0.0",
        "try_borrow_mut()",
    ] {
        assert!(api.contains(required), "圆角 API 缺少 {required}");
    }

    let window = source("vendor/gpui-windows/src/window.rs");
    for required in [
        "crate::window_clip::register_window_renderer(hwnd, &inner.state.renderer);",
        "crate::window_clip::unregister_window_renderer(hwnd);",
    ] {
        assert!(window.contains(required), "窗口生命周期缺少 {required}");
    }

    let exports = source("vendor/gpui-windows/src/gpui_windows.rs");
    assert!(
        exports.contains("pub use window_clip::set_window_corner_radius;"),
        "公开圆角入口没有导出"
    );
    assert!(
        source("vendor/gpui-d3d11/build.rs").contains("fn compile_shaders"),
        "D3D11 vendor 缺少 shader 构建脚本"
    );

    let direct_write = source("vendor/gpui-windows/src/direct_write.rs");
    for required in [
        "custom_font_collection: &IDWriteFontCollection1,",
        "let custom_font_set = custom_font_collection.GetFontSet()?;",
        "target_collection.as_ref(),",
        "if !params.subpixel_rendering {",
        "DWRITE_GRID_FIT_MODE_DISABLED,",
    ] {
        assert!(
            direct_write.contains(required),
            "DirectWrite 自定义字体与灰度平滑补丁缺少 {required}"
        );
    }
}
