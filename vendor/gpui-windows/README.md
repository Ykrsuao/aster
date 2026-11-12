# Windows 合成圆角补丁

此目录来自 crates.io 的 `gpui-pre-windows 0.3.10`，对应 Zed 提交
`08cbb88a152c3751a43e853425a70e9f631a5918`。保留发布包的 `Cargo.toml`、
`build.rs`、`LICENSE-APACHE` 和 `src/`；不复制 registry 元数据或独立锁文件。
根包通过 Cargo patch 与 Windows 专属直接依赖共用这一份平台实现。

补丁让应用在保留自绘轻阴影时，为完整客户区设置抗锯齿圆角。窗口布局、
交换链格式及上游绘制流程保持原有职责；圆角由 DirectComposition 裁剪整棵
visual，内容背景、子元素和延迟绘制均受同一轮廓约束。

上游文件只修改三处，新增代码以 `Local fork patch` 标记：

- `src/gpui_windows.rs`：公开 `set_window_corner_radius` 能力入口。
- `src/window.rs`：由窗口持有共享渲染器，在原生创建、销毁边界登记和撤销
  当前线程的弱引用；入口不读取外部窗口的 userdata。
- `src/directx_renderer.rs`：给根 visual 设置四角 rectangle clip，并显式启用
  `DCOMPOSITION_BORDER_MODE_SOFT`。裁剪随客户区物理尺寸更新，设备恢复时在
  绑定交换链的同一事务里重建。期望半径与设备对象分离，提交失败保留重试状态。

新模块 `src/window_clip.rs` 提供安全入口：

```rust
pub fn set_window_corner_radius(
    hwnd: std::num::NonZeroIsize,
    radius_px: Option<f32>,
) -> anyhow::Result<()>;
```

半径使用物理像素。`None` 清除裁剪，`Some(0.0)` 使用矩形裁剪；应用在 DPI
或窗口模式变化时更新半径。入口拒绝负值、非有限数、外部窗口、错误线程、
已销毁窗口、正在借用的渲染器以及没有 DirectComposition 的窗口。

在仓库根目录运行补丁测试与静态检查：

```powershell
cargo test -p gpui-pre-windows window_clip:: -- --test-threads=1
cargo test -p gpui-pre-windows corner_clip_tests:: -- --test-threads=1
cargo clippy -p gpui-pre-windows --all-targets -- -D warnings
```

五项补丁测试使用隐藏原生窗口和真实 DirectComposition 对象，覆盖能力边界、
弱引用生命周期、半径变化、尺寸变化、清除裁剪与设备恢复。它们验证原生调用
和对象生命周期；最终圆角覆盖率仍须通过应用的真机截图检查，不能用交换链
读回代替桌面合成后的画面。升级时保留补丁、重跑测试并复查四角与阴影。
