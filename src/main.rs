mod ai_input;
mod app;
mod assets;
mod content;
mod edge_gesture;
mod edge_spacer;
mod project;
mod reveal;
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
        let font = assets::Embedded::get("fonts/NotoSansSC-VF.ttf")
            .expect("embedded font missing: fonts/NotoSansSC-VF.ttf");
        cx.text_system()
            .add_fonts(vec![font.data])
            .expect("failed to register embedded Noto Sans SC");
        gpui_component::init(cx);
        // 组件库「muted」文字(输入框占位符等)取 gray-400/gray-300 之间:真实输入框
        // 占位符应比正文明显浅(原设计稿是静态图,#666666 画得偏深),也让光标凸显;
        // gray-400 #98A2B3 仍偏深,再浅一档,但不到 gray-300 #D0D5DD 那么虚
        gpui_component::Theme::global_mut(cx).muted_foreground =
            rgb(theme::TEXT_PLACEHOLDER).into();
        // 输入光标 gray-600:#344054 看着近黑、品牌蓝太跳,取中间档
        gpui_component::Theme::global_mut(cx).caret = rgb(0x475467).into();
        // 整窗字体 Noto Sans SC(思源黑体,系统已装):中英文同族一致,
        // 替代 .SystemUIFont(Windows 下 Segoe UI + 雅黑混排的"出厂感"来源)
        gpui_component::Theme::global_mut(cx).font_family = "Noto Sans SC".into();

        let window_options = WindowOptions {
                titlebar: Some(TitleBar::title_bar_options()),
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(120.), px(80.)),
                    size: size(px(1600.), px(900.)),
                })),
                // 最小尺寸兜底:输入卡 760 是 1:1 设计稿几何、不自适应收窄,
                // 下限须覆盖「面板默认开 280 + 左垫片 31 + 卡 760」的常态不裁卡;
                // 面板手动拖到 480 的极端仍可能裁,属已知边界,不为它抬高下限
                window_min_size: Some(size(px(1080.), px(600.))),
                ..Default::default()
            };

        cx.open_window(window_options, |window, cx| {
                let view = cx.new(|cx| app::AetherApp::new(window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            })
            .expect("Failed to open window");
        cx.activate(true);
    });
}
