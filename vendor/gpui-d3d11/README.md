# GPUI D3D11 本地补丁

此目录是 `gpui-pre-d3d11` 0.3.16 的精简快照，对应 Zed 提交 `344bcda`。许可证与上游 Apache-2.0 声明随快照保留。

`src/directx_renderer.rs` 保留窗口圆角状态，并使用 DirectComposition 软裁剪设置和更新客户区圆角；裁剪几何随窗口尺寸变化重算。`build.rs` 是上游 shader 构建脚本，编译器需要它将 HLSL 编进 crate。

根包通过 `[patch.crates-io]` 使用此目录。`cargo test --test windows_vendor_patch` 检查软裁剪入口与 shader 构建脚本；Windows MSVC 构建验证实际平台代码。
