# 显隐生命周期 `reveal.rs`

> `CLAUDE.md` 的「模块地图」指向本文件。**代码注释是这个仓库唯一的决策记录**,文档只是它的目录。
> 文中用「…」引小节名,对照:布局与悬浮层级 → `layers.md`;图层1 公共构件、边缘展开策略 → `chrome-and-gesture.md`;Reveal 状态模块 → `reveal.md`;会话面板、一轮拖拽的接线 → `panels.md`;入口行图标动效、页面路由 → `entry-and-pages.md`;状态组件 vs 纯函数、主题 / 字体 / 资源 → `state-and-assets.md`;视觉准则、常用命令、依赖铁律 仍在 `CLAUDE.md`。

## Reveal 状态模块

`reveal.rs::RevealController` 是显隐生命周期的深模块,由 **2 个 adapter / 4 个实例**共用(`EdgeSpacer` ×3 + `SidebarPanel`)。seam 是 `RevealHost` 的默认方法——`set_target` / `target` / `is_target_open` / `is_occupied` / `open` / `close`——以及展示交接 `render` / `compose`。adapter 实现**控制器存放处**(`reveal_controller` / `reveal_controller_mut`)与**实时端点** `reveal_extent()`(让位块是 `BAR_SIZE`,面板是实时拖拽宽度),调用方不接触转场起点、`epoch` 或释放票据。

- **默认方法直接承担转移和接线**:两个 adapter 共用 `open` / `close` 等动词,只有额外记账才覆盖;目前没有 adapter 覆盖(`SidebarPanel::open` 曾在展开时收束模式滑块起点,够不到切页路径,2026-10-15 改由 `ModeSwitch::present` 处理,见 `panels.md`)。`drag_session::ResizeHost` 只管载荷类型与 `drag_to` / `stop_drag`。以前 trait、同名自由函数、控制器形成三层转发,测试绕过调用方的 seam;现在生命周期测试直接调用生产使用的方法。
- **稳定规格与初始态**:`RevealController::new(RevealSpec { key, dimension, timing }, target, cx)` 在构造时确定元素身份、尺寸维度和档位。初始 Open 直接按实时完整尺寸展示,初始 Closed 不占用;构造本身不启动转场。
- **目标态与占用态**:目标态是用户最近一次意图,指令接受后立即变化；占用态是界面空间排他权,展开立即取得,正常收回到释放期限才交还。收回期间允许 `Closed + Occupied`。底栏按钮与同边反向读目标态,其它边的排他读占用态。`target()` 不需要时钟,`is_occupied(now)` 同时检查释放期限;两者保持独立读口。
- **档位按位移量级选择**:`Timing::Spacer` 为 150ms `ease_out_quint`,会话面板使用 `Timing::Panel` 的 400ms `ease_in_out`。开合与反向都使用本实例的完整档位。面板曾共用 150ms quint,几百像素的位移集中在前几帧,用户读成硬跳;300ms 减速也被反馈过快,因此改为当前缓入缓出。`Timing::sample` 直接调用 GPUI 缓动函数,插值只在 `lerp_size` 一处。**正常收回的释放期限是本档时长 + 10ms**(`hide_delay()`):面板若沿用让位块的 160ms 期限,会在动画中途退出布局。

- **展示只采一次**:`compose(host, window, cx, build)` 用 executor 时钟取得尺寸与占用态,连同稳定规格交给不可变的 `Presentation`。`size()` 供本次布局投影使用;`surface(factory)` 在占用时直接把同一个尺寸应用到 `Div` 的宽/高,并使用稳定 `spec.key` 作为元素身份,已释放时不执行工厂。`build` 总会执行;会话面板在同一个样本里既定表面宽度、又判断调宽柄放不放得下。只有尺寸仍在过渡时才调用 `request_animation_frame`;尾部 10ms 释放余量交给已有期限任务。
- **单个表面用便捷入口**:`render(host, window, cx, factory)` 经同一个 `compose` 与 `Presentation::surface` 交接,`EdgeSpacer` 只提供元素工厂,无需取时钟、处理系统设置或请求下一帧。`SidebarPanel` 直接用 `compose`:可见宽度不足一个柄宽时(收起动画末段)不画调宽柄,这个判断与表面宽度读同一个样本。
- **事件采样与展示共用时间线**:中途反向的起点由控制器按指令时刻与实时端点采样,与展示读取同一转场起点和缓动;**同一画面的多个布局投影仍须共用 `Presentation`**,父子分别调用 `now()` 并不保证同一采样。此前元素渲染自行计时,即使缓动公式相同,也会与控制器在指令接受时记录的起点错开。
- **跟随系统动画设置**:接受目标变化时,以及展示交接时,都会读取 `cx.reduce_motion()`。减少动态效果时立即兑现目标尺寸与占用态,清理转场、到期标记和旧任务;关闭立即释放,展开立即完整占用。展示期间切换设置也会落定当前转场,重新允许动画后不会复活旧进度。Windows 仍由 `gpui_component::init` 在启动时读取系统设置。

- **拖拽调宽直接改实时端点**:展示与反向起点每次都按 `reveal_extent()` 采样,拖拽不经过转场、不另起缓动,跟手宽度逐像素贴着鼠标。旧实现曾另存一份动画端点当采样替身,拖拽改宽后它留在旧宽度,下一次转场就从错的起点出发。

- **转移、通知与释放任务归模块所有**:正常动画下重复目标是 no-op;收回签发带 epoch 和到期时刻的票据,只有当前一轮、目标仍 Closed 且已经到期才可释放。任务只补等到原票据的期限,已到期则在获调度后立即处理。2026-09-16 的调度测试曾抓到任务晚 80ms 启动后又等完整 160ms,通知因此拖到 240ms,与到期查询不同步。
- **释放任务与期限兜底同时保留**:控制器持有 `Task`,新一轮收回替换旧任务,反向展开清掉旧任务和 `release_due`;`is_occupied` 与展示采样也各自按同一到期规则判定释放。2026-09-07 底边快速开关曾因释放只押在脱离所有权的任务上而永久占用,把三条边的排他一起锁死。任务所有权保证正常释放,期限保证任务不运行也不会永久占用;反向时若遗漏旧期限,又会把正在展开的一轮误判为已释放。
- **转场身份与元素身份分开**:`epoch` 只保护转场和释放票据,稳定 `spec.key` 不随转场改变。空间不足时的 `close_immediately` 立即落定关闭并使旧票据失效,保留控制器和用户宽度,不靠重建控制器清零状态。

- **真实接线与中途几何在 `reveal/lifecycle_tests.rs` 测**:测试 host 经 `RevealHost` 和展示入口覆盖展开、到期释放、晚调度、重复目标、反向、连续开关、实例隔离与通知。减少动态效果的用例直接对齐采样尺寸、实际布局与占用;正常动画推进虚拟时钟并调用 `Window::simulate_next_frame`,可量中途尺寸、终点停帧与设置切换后不重播。原有释放测试仍观察通知和自动退出布局,不人工兑现票据。制造晚调度时使用 `dispatcher.scheduler().clock().advance`,再显式调度;`executor.advance_clock` 会先运行排队任务,无法制造同一条件。
- **纯转移契约与应用几何各测所在 seam**:`reveal.rs` 的内部测试守早到/重复/旧票据、正常两档时长和释放余量、初始 Open、反向、空间不足时的立即关闭,以及任务完全不运行时的期限兜底。`app/tests/` 下的整窗测试用虚拟时钟和模拟帧守左面板的开合与拖拽、输入卡位置,等待助手不再依赖真实 `sleep`。测试数量与本次执行结果以 `cargo test` 输出为准。
- **其它动效独立**:模式切换器滑块(`sidebar_panel/mode_switch.rs`,200ms,`ModeSwitch` 自持起点与 executor 时钟,`present` 采样并自行请求帧)和入口行图标(`row_icon.rs`,`layer_anim_id`)各自计时,不走 reveal 展示交接。

