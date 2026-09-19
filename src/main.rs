mod ai_input;
mod app;
mod assets;
mod chrome;
mod drag_session;
mod edge_gesture;
mod edge_spacer;
// 目录选择器的缝跨平台编译;平台差异关在模块内部(见该文件头注释)
mod folder_picker;
mod page;
mod project;
mod resize_drag;
mod reveal;
mod right_panel;
mod row_icon;
mod sidebar;
mod sidebar_panel;
mod status_bar;
mod theme;
mod title_bar;

use gpui::*;
use gpui_component::{Root, TitleBar};

fn main() {
    let app = gpui_platform::application().with_assets(assets::Assets);

    app.run(move |cx| {
        // 注册内嵌的思源黑体可变字体(assets/fonts,SIL OFL 许可,license 同目录):
        // 没装该字体的机器上不再静默回退 Segoe UI + 雅黑混排,任何机器逐像素一致。
        // 必须在任何文本渲染前注册;文件与本机 C:\Windows\Fonts 同源,视觉零差异。
        let font_path = assets::FONT_NOTO_SANS_SC;
        let font = assets::Embedded::get(font_path)
            .unwrap_or_else(|| panic!("embedded font missing: {font_path}"));
        cx.text_system()
            .add_fonts(vec![font.data])
            .expect("failed to register embedded Noto Sans SC");
        gpui_component::init(cx);
        // 组件库全局主题的三槽覆盖(一次性拿 global_mut,不分三次)
        let global = gpui_component::Theme::global_mut(cx);
        // 组件库「muted」文字(输入框占位符等)取 gray-400/gray-300 之间:真实输入框
        // 占位符应比正文明显浅(原设计稿是静态图,#666666 画得偏深),也让光标凸显;
        // gray-400 #98A2B3 仍偏深,再浅一档,但不到 gray-300 #D0D5DD 那么虚
        global.muted_foreground = rgb(theme::TEXT_PLACEHOLDER).into();
        // 输入光标 gray-600(取值理由见 theme::CARET)
        global.caret = rgb(theme::CARET).into();
        // 整窗字体(内嵌思源黑体):中英文同族一致,替代 .SystemUIFont
        // (Windows 下 Segoe UI + 雅黑混排的「出厂感」来源)。族名是 `assets::FONT_FAMILY`
        // 而不是裸字面量——它必须等于上面那个字体文件里的 family,有测试直接查文件守。
        global.font_family = assets::FONT_FAMILY.into();

        let window_options = WindowOptions {
            titlebar: Some(TitleBar::title_bar_options()),
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(120.), px(80.)),
                size: size(px(1600.), px(900.)),
            })),
            // 最小尺寸兜底:输入卡已自适应收窄(上限 760 + 左右各 48 边距,
            // 见 ai_input::AiInput::render),下限只需保证常态可用——面板默认开 280
            // 时卡仍有 ~400 宽。
            // 面板手动拖到 480 的极端会把卡挤到 ~200,属已知边界,不为它抬高下限。
            // (2026-08-16 前这里钉 1080,是「卡固定 760 不自适应」时代的旧决策,
            // 与后来的自适应意图脱节,导致缩窗时卡几乎不收窄、只涨边距。)
            window_min_size: Some(size(px(800.), px(600.))),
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
