mod ai_input;
mod app;
mod assets;
mod chrome;
mod drag_session;
mod edge_gesture;
mod edge_spacer;
// 目录选择器的缝跨平台编译;平台差异关在模块内部(见该文件头注释)
mod folder_picker;
// 图标准备与验收共用登记规则;纯吸附算法仍在 icon_hint。
mod icon_asset;
mod icon_hint;
mod page;
mod pane_header;
mod project;
mod resize_drag;
mod reveal;
mod right_panel;
mod row_icon;
mod scrollbar;
mod sidebar;
mod sidebar_panel;
// 主内容宽度怎么分给输入区、右面板与左面板(纯决策,见该文件头注释)
mod space_budget;
mod status_bar;
mod theme;
mod title_bar;
mod wordmark;

use gpui::*;
use gpui_component::{Root, TitleBar};

fn main() {
    let app = gpui_platform::application().with_assets(assets::Assets);

    app.run(move |cx| {
        gpui_component::init(cx);
        // 上游 500ms 悬停延迟在图标密集的 chrome 上偏迟钝(2026-08-16 用户反馈);
        // 200ms 仍能滤掉划过图标的光标,与常见系统悬停延迟一致。
        // (旧 vendor 补丁 ④ 直接改常量,上游有了 `TooltipDefaults` 后改为配置。)
        gpui_component::tooltip::TooltipDefaults::new()
            .with_show_delay(std::time::Duration::from_millis(200))
            .install(cx);
        // 字体沿用组件库默认的系统字体;这里只覆盖占位符与光标颜色。
        let global = gpui_component::Theme::global_mut(cx);
        // 组件库「muted」文字(输入框占位符等)取 gray-400/gray-300 之间:真实输入框
        // 占位符应比正文明显浅(原设计稿是静态图,#666666 画得偏深),也让光标凸显;
        // gray-400 #98A2B3 仍偏深,再浅一档,但不到 gray-300 #D0D5DD 那么虚
        global.muted_foreground = rgb(theme::TEXT_PLACEHOLDER).into();
        // 输入光标 gray-600(取值理由见 theme::CARET)
        global.caret = rgb(theme::CARET).into();
        let window_options = WindowOptions {
            titlebar: Some(TitleBar::title_bar_options()),
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(120.), px(80.)),
                size: size(px(1600.), px(900.)),
            })),
            // 最小尺寸兜底:宽度下限与它的依据(面板默认开时卡仍有舒适宽度)在
            // `ai_input::MIN_WINDOW_W`,关系由那边的编译期断言守;高度 600 只需常态可用。
            window_min_size: Some(size(px(ai_input::MIN_WINDOW_W), px(600.))),
            ..Default::default()
        };

        cx.open_window(window_options, |window, cx| {
            let view = cx.new(|cx| app::RivusApp::new(window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        })
        .expect("Failed to open window");
        cx.activate(true);
    });
}
