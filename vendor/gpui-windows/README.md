# GPUI Windows 本地补丁

此目录是 `gpui-pre-windows` 0.3.16 的精简快照，对应 Zed 提交 `344bcda`。许可证与上游 Apache-2.0 声明随快照保留。

本地补丁在 `src/window_clip.rs` 提供 DirectComposition 窗口圆角 API；`src/window.rs` 在窗口创建时登记渲染器，并在原生窗口销毁时清理登记；`src/gpui_windows.rs` 导出 API。登记表只保存当前 UI 线程上的弱引用，避免圆角调用延长渲染器生命周期。

根包通过 `[patch.crates-io]` 使用此目录。`cargo test --test windows_vendor_patch` 检查公开 API、登记与销毁清理；Windows 构建由根包的 MSVC CI 验证。
