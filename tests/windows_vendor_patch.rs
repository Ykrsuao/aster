//! 平台升级时，公开入口仍可能保留但圆角退回默认硬边；这项护栏检查柔和裁剪路径。

use std::{fs, path::PathBuf};

fn source(path: &str) -> String {
    fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path))
        .unwrap_or_else(|error| panic!("读不到 {path}: {error}"))
        .replace("\r\n", "\n")
}

#[test]
fn platform_upgrade_preserves_soft_window_clipping_and_lifecycle_hooks() {
    let renderer = source("vendor/gpui-windows/src/directx_renderer.rs");
    for required in [
        ".SetBorderMode(DCOMPOSITION_BORDER_MODE_SOFT)?;",
        "self.comp_visual.SetClip(&clip)?;",
        "composition.set_corner_clip(self.corner_radius, width, height)?;",
        "composition.set_corner_clip(self.corner_radius, self.width, self.height)?;",
    ] {
        assert!(renderer.contains(required), "平台补丁缺少 {required}");
    }

    let window = source("vendor/gpui-windows/src/window.rs");
    for required in [
        "crate::window_clip::register_window_renderer(hwnd, &window_state.state.renderer);",
        "crate::window_clip::unregister_window_renderer(hwnd);",
    ] {
        assert!(window.contains(required), "窗口生命周期缺少 {required}");
    }
}
