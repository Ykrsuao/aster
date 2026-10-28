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
        chrome::install_tooltip_defaults(cx);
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
                // 2026-10-28 用户嫌 1600×900 太大,当场调出来的:先 1440×900 嫌高、
                // 1440×810 嫌矮、取中 855,再要宽一点取 1440 与 1600 的中点 1520。
                // 测试仍在 1600×900 下跑,它们量的是布局规则,不依赖这个默认值。
                size: size(px(1520.), px(855.)),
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
