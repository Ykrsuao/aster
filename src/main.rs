mod ai_input;
mod app;
mod assets;
mod chat_projects;
mod chrome;
mod drag_session;
mod edge_gesture;
mod edge_spacer;
// 目录选择器的缝跨平台编译;平台差异关在模块内部(见该文件头注释)
mod folder_picker;
// 图标准备与验收共用登记规则;纯吸附算法仍在 icon_hint。
mod icon_asset;
mod icon_hint;
mod logo;
mod page;
mod preferences;
mod project;
mod resize_drag;
mod reveal;
mod row_icon;
mod scrollbar;
mod settings;
mod sidebar;
mod sidebar_panel;
// 主内容放不下本页内容时让左面板让位(纯决策,见该文件头注释)
mod space_budget;
mod splash;
mod theme;
mod title_bar;
mod window_shadow;
mod wordmark;

use gpui::*;
use gpui_component::{Root, TitleBar};

fn main() {
    let app = gpui_platform::application().with_assets(assets::Assets);

    app.run(move |cx| {
        cx.set_app_identity(env!("CARGO_PKG_NAME"), "Aster");
        // Windows 默认 ClearType 子像素渲染会给 Inter / 鸿蒙黑体的曲线带来彩边与锯齿，
        // 统一启用灰度抗锯齿配合 DirectWrite 对称平滑保持笔画流畅。
        cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
        gpui_component::init(cx);
        if let Err(error) = theme::register_fonts(cx) {
            eprintln!("注册界面字体失败: {error:#}");
        }
        settings::init(cx);
        chrome::install_tooltip_defaults(cx);
        theme::apply(gpui_component::ThemeMode::Light, cx);
        let window_options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("Aster".into()),
                ..TitleBar::title_bar_options()
            }),
            app_id: Some(env!("CARGO_PKG_NAME").into()),
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(120.), px(80.)),
                // 默认窗口尺寸；布局测试使用独立的窗口尺寸。
                size: size(px(1400.), px(900.)),
            })),
            // 最小尺寸兜底:宽度下限与它的依据(面板默认开时卡仍有舒适宽度)在
            // `ai_input::MIN_WINDOW_W`,关系由那边的编译期断言守;高度 600 只需常态可用。
            window_min_size: Some(size(px(ai_input::MIN_WINDOW_W), px(600.))),
            ..Default::default()
        };

        let opening = cx.open_window(window_options, |window, cx| {
            window_shadow::install(window, theme::colors(cx).window_border);
            let view = cx.new(|cx| app::AsterApp::new(window, cx));
            cx.new(|cx| theme::apply_ui_font_fallbacks(Root::new(view, window, cx)))
        });
        // 本应用不装日志后端；主窗口建不成时消息循环不会自行退出，须报错并退出。
        cx.spawn(async move |cx| {
            let result = opening.await;
            cx.update(|cx| match result {
                Ok(_) => cx.activate(true),
                Err(error) => {
                    eprintln!("打开主窗口失败: {error:#}");
                    cx.quit();
                }
            });
        })
        .detach();
    });
}
