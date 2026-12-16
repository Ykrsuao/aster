//! 设置窗口独立于主页面；分类、搜索和滚动保存在窗口内，不持有主页面状态。

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::{
    button::{Button, ButtonCustomVariant, ButtonVariants},
    dialog::Cancel,
    h_flex,
    input::{Input, InputEvent, InputState},
    scroll::{Scrollbar, ScrollbarMode, ScrollbarMotion},
    v_flex, Icon, Root, Selectable as _, TitleBar,
};
use std::collections::{HashMap, HashSet};

use crate::assets::icons;
use crate::chrome::{NAV_ITEM_INSET, TEXT_LINE_H, TEXT_SIZE};
use crate::preferences::Preferences;
use crate::{scrollbar, theme, title_bar};

mod pages;

actions!(settings, [OpenSettings]);

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-,", OpenSettings, None),
        // 某些 Windows 环境会拦截 Ctrl+,，备用键让设置仍可打开。
        KeyBinding::new("ctrl-alt-s", OpenSettings, None),
    ]);
    cx.on_action(|_: &OpenSettings, cx| {
        let Some(parent) = cx.active_window() else {
            return;
        };
        cx.defer(move |cx| {
            _ = parent.update(cx, |_, window, cx| {
                // 快捷键也可能从展开的菜单触发，先归还焦点再激活独立窗口。
                dismiss_focused_menu(window, cx);
                window.defer(cx, |window, cx| {
                    open(window, cx);
                });
            });
        });
    });
}

fn dismiss_focused_menu(window: &mut Window, cx: &mut App) {
    // 表单弹窗也处理 Cancel，只在当前窗口的焦点属于菜单时派发。
    if window
        .context_stack()
        .iter()
        .any(|context| context.contains("PopupMenu"))
    {
        window.dispatch_action(Box::new(Cancel), cx);
    }
}

const WINDOW_W: f32 = 900.;
const WINDOW_H: f32 = 750.;
const MIN_WINDOW_W: f32 = 800.;
const MIN_WINDOW_H: f32 = 520.;
// 设置导航保持窄列，内容按编辑器设置页的阅读宽度展开。
const NAVIGATION_W: f32 = 224.;
const CONTENT_MAX_W: f32 = 728.;
const INSET: f32 = NAV_ITEM_INSET * 4.;
const CONTENT_INSET: f32 = INSET * 2.;
const SETTING_TEXT_SIZE: f32 = TEXT_SIZE + 1.;
const SETTING_LINE_H: f32 = TEXT_LINE_H + 1.;
const CONTROL_H: f32 = INSET * 1.75;

#[derive(Default)]
struct SettingsWindowHandle {
    window: Option<WindowHandle<Root>>,
    opening: bool,
}

impl Global for SettingsWindowHandle {}

/// 有效句柄只激活原窗口；已关闭的句柄不再有效，重新打开从常规页开始。
pub fn open(parent: &Window, cx: &mut App) {
    if let Some(state) = cx.try_global::<SettingsWindowHandle>() {
        if state.opening {
            return;
        }
        if let Some(handle) = state.window {
            // 在设置窗口自身按快捷键时，当前窗口正在借用中，无需重复激活。
            if parent.window_handle() == handle.into()
                || handle
                    .update(cx, |_, window, _| window.activate_window())
                    .is_ok()
            {
                return;
            }
        }
    }

    let display = parent.display(cx);
    let display_id = display.as_ref().map(|display| display.id());
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("设置 · Aster".into()),
            ..TitleBar::title_bar_options()
        }),
        app_id: Some(env!("CARGO_PKG_NAME").into()),
        window_bounds: Some(WindowBounds::Windowed(initial_bounds(
            parent.bounds(),
            display.as_ref().map(|display| display.visible_bounds()),
        ))),
        display_id,
        window_min_size: Some(size(px(MIN_WINDOW_W), px(MIN_WINDOW_H))),
        ..Default::default()
    };
    let task = cx.open_window(options, |window, cx| {
        crate::window_shadow::install(window, theme::colors(cx).window_border);
        let view = cx.new(|cx| SettingsWindow::new(window, cx));
        cx.new(|cx| theme::apply_ui_font_fallbacks(Root::new(view, window, cx)))
    });
    cx.set_global(SettingsWindowHandle {
        window: None,
        opening: true,
    });
    cx.spawn(async move |cx| {
        let result = task.await;
        if let Err(error) = &result {
            eprintln!("打开设置失败: {error:#}");
        }
        cx.update(|cx| {
            cx.set_global(SettingsWindowHandle {
                window: result.ok(),
                opening: false,
            });
        });
    })
    .detach();
}

/// 相对主窗口水平居中，上方只分配四分之一的剩余空间；屏幕边缘以可用工作区兜底。
fn initial_bounds(parent: Bounds<Pixels>, visible: Option<Bounds<Pixels>>) -> Bounds<Pixels> {
    let mut window_size = size(px(WINDOW_W), px(WINDOW_H));
    if let Some(visible) = visible {
        window_size = window_size
            .min(&visible.size)
            .max(&size(px(MIN_WINDOW_W), px(MIN_WINDOW_H)));
    }
    let mut origin = point(
        parent.center().x - window_size.width / 2.,
        parent.top() + (parent.size.height - window_size.height).max(px(0.)) / 4.,
    );
    if let Some(visible) = visible {
        origin.x = origin.x.clamp(
            visible.left(),
            (visible.right() - window_size.width).max(visible.left()),
        );
        origin.y = origin.y.clamp(
            visible.top(),
            (visible.bottom() - window_size.height).max(visible.top()),
        );
    }
    Bounds::new(origin, window_size)
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
enum SettingsPage {
    #[default]
    General,
    Appearance,
    Voice,
    Storage,
    Configuration,
    Personalization,
    Shortcuts,
    Plugins,
    ComputerUse,
    Browser,
    Hooks,
    Connections,
    Git,
    Environments,
    Worktrees,
}

impl SettingsPage {
    fn all() -> impl Iterator<Item = Self> {
        [
            Self::General,
            Self::Appearance,
            Self::Voice,
            Self::Storage,
            Self::Configuration,
            Self::Personalization,
            Self::Shortcuts,
            Self::Plugins,
            Self::ComputerUse,
            Self::Browser,
            Self::Hooks,
            Self::Connections,
            Self::Git,
            Self::Environments,
            Self::Worktrees,
        ]
        .into_iter()
    }

    fn id(self) -> &'static str {
        match self {
            Self::General => "settings-nav-general",
            Self::Appearance => "settings-nav-appearance",
            Self::Voice => "settings-nav-voice",
            Self::Storage => "settings-nav-storage",
            Self::Configuration => "settings-nav-configuration",
            Self::Personalization => "settings-nav-personalization",
            Self::Shortcuts => "settings-nav-shortcuts",
            Self::Plugins => "settings-nav-plugins",
            Self::ComputerUse => "settings-nav-computer-use",
            Self::Browser => "settings-nav-browser",
            Self::Hooks => "settings-nav-hooks",
            Self::Connections => "settings-nav-connections",
            Self::Git => "settings-nav-git",
            Self::Environments => "settings-nav-environments",
            Self::Worktrees => "settings-nav-worktrees",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::General => "常规",
            Self::Appearance => "外观",
            Self::Voice => "语音",
            Self::Storage => "存储",
            Self::Configuration => "配置",
            Self::Personalization => "个性化",
            Self::Shortcuts => "键盘快捷键",
            Self::Plugins => "插件",
            Self::ComputerUse => "电脑操控",
            Self::Browser => "浏览器",
            Self::Hooks => "钩子",
            Self::Connections => "连接",
            Self::Git => "Git",
            Self::Environments => "环境",
            Self::Worktrees => "工作树",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::General => "权限、文件打开位置、语言、编辑器、发送快捷键与通知",
            Self::Appearance => "主题、浅色、深色与跟随系统模式、颜色和字体",
            Self::Voice => "语音输入与语音对话",
            Self::Storage => "管理本地聊天记录与存储空间",
            Self::Configuration => "模型服务与运行配置",
            Self::Personalization => "个人资料、自定义指令与记忆",
            Self::Shortcuts => "发送、换行、复制与粘贴等键盘操作",
            Self::Plugins => "管理应用与工具插件",
            Self::ComputerUse => "电脑操控与应用交互",
            Self::Browser => "浏览器与网页访问",
            Self::Hooks => "在指定事件发生时运行操作",
            Self::Connections => "管理远程主机与服务连接",
            Self::Git => "版本控制、提交与分支",
            Self::Environments => "项目运行环境与初始化",
            Self::Worktrees => "Git 工作树与独立工作目录",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::General => icons::SETTINGS,
            Self::Appearance => icons::SUN,
            Self::Voice => icons::MIC,
            Self::Storage => icons::HARD_DRIVE,
            Self::Configuration => icons::SQUARE_TERMINAL,
            Self::Personalization => icons::SLIDERS_HORIZONTAL,
            Self::Shortcuts => icons::KEYBOARD,
            Self::Plugins => icons::PLUG,
            Self::ComputerUse => icons::MOUSE_POINTER,
            Self::Browser => icons::PANELS_TOP_LEFT,
            Self::Hooks => icons::WEBHOOK,
            Self::Connections => icons::GLOBE,
            Self::Git => icons::GIT_BRANCH,
            Self::Environments => icons::COMPUTER,
            Self::Worktrees => icons::ARROW_UP_RIGHT,
        }
    }

    fn matches(self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        self.title().to_lowercase().contains(&query)
            || self.description().to_lowercase().contains(&query)
            || (self == Self::Worktrees && "worktrees".contains(&query))
    }
}

struct SettingsWindow {
    page: SettingsPage,
    expanded_pages: HashSet<SettingsPage>,
    selected_section: Option<usize>,
    pending_section: Option<usize>,
    page_contents: HashMap<SettingsPage, pages::PageContent>,
    search: Entity<InputState>,
    scroll: ScrollHandle,
    navigation_scroll: ScrollHandle,
}

impl SettingsWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::observe_system_appearance(window);
        // 菜单的手势拦截由所有窗口共享，切回主窗口时要及时释放。
        cx.observe_window_activation(window, |_, window, cx| {
            if !window.is_window_active() {
                dismiss_focused_menu(window, cx);
            }
        })
        .detach();
        cx.observe_global::<Preferences>(|_, cx| cx.notify())
            .detach();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索设置"));
        cx.subscribe(&search, |settings, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                settings.scroll.set_offset(Point::default());
                if !settings.search.read(cx).value().trim().is_empty() {
                    settings.selected_section = None;
                    settings.pending_section = None;
                }
                cx.notify();
            }
        })
        .detach();
        let scroll = ScrollHandle::new();
        let page_contents = SettingsPage::all()
            .map(|page| (page, pages::PageContent::new(page, scroll.clone())))
            .collect();
        Self {
            page: SettingsPage::default(),
            expanded_pages: HashSet::new(),
            selected_section: None,
            pending_section: None,
            page_contents,
            search,
            scroll,
            navigation_scroll: ScrollHandle::new(),
        }
    }

    fn select_page(&mut self, page: SettingsPage, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        self.selected_section = None;
        self.pending_section = None;
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.scroll.set_offset(Point::default());
        cx.notify();
    }

    fn select_section(
        &mut self,
        page: SettingsPage,
        section: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_page(page, window, cx);
        self.selected_section = Some(section);
        self.pending_section = Some(section);
    }

    fn navigation_item(
        &self,
        page: SettingsPage,
        colors: &'static theme::Palette,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let selected = self.page == page && self.selected_section.is_none();
        let expanded = self.expanded_pages.contains(&page);
        let has_sections = self.page_contents[&page].section_titles().len() > 0;
        let item = Button::new(page.id())
            .debug_selector(move || page.id().into())
            .accessibility_label(page.title())
            .custom(
                ButtonCustomVariant::new(cx)
                    .foreground(
                        rgb(if selected {
                            colors.panel_text
                        } else {
                            colors.entry_inactive_ink
                        })
                        .into(),
                    )
                    .color(if selected {
                        rgb(colors.row_bg_selected).into()
                    } else {
                        rgba(0).into()
                    })
                    .hover(
                        rgb(if selected {
                            colors.row_bg_selected
                        } else {
                            colors.row_bg_hover
                        })
                        .into(),
                    )
                    .active(rgb(colors.row_bg_selected).into()),
            )
            .selected(selected)
            .w_full()
            .h(px(CONTROL_H))
            .flex_none()
            .px(px(NAV_ITEM_INSET))
            .rounded(px(NAV_ITEM_INSET))
            .border_0()
            .child(
                h_flex()
                    .w_full()
                    .gap(px(NAV_ITEM_INSET * 2.))
                    .text_size(px(SETTING_TEXT_SIZE))
                    .line_height(px(SETTING_LINE_H))
                    .child(
                        div()
                            .size(px(CONTROL_H - NAV_ITEM_INSET * 2.))
                            .flex_none()
                            .when(has_sections, |slot| {
                                slot.child(
                                    Button::new(SharedString::from(format!(
                                        "{}-toggle",
                                        page.id()
                                    )))
                                    .debug_selector(move || format!("{}-toggle", page.id()))
                                    .accessibility_label(format!(
                                        "{}{}",
                                        if expanded { "收起" } else { "展开" },
                                        page.title()
                                    ))
                                    .custom(
                                        ButtonCustomVariant::new(cx)
                                            .foreground(rgb(colors.panel_label).into())
                                            .color(rgba(0).into())
                                            .hover(rgba(0).into())
                                            .active(rgba(0).into()),
                                    )
                                    .size_full()
                                    .p_0()
                                    .border_0()
                                    .child(icon(icons::CHEVRON_DOWN).rotate(radians(if expanded {
                                        0.
                                    } else {
                                        -std::f32::consts::FRAC_PI_2
                                    })))
                                    .on_click(cx.listener(move |settings, _, _, cx| {
                                        // 箭头只折叠导航，不切换正在阅读的设置页。
                                        cx.stop_propagation();
                                        if !settings.expanded_pages.insert(page) {
                                            settings.expanded_pages.remove(&page);
                                        }
                                        cx.notify();
                                    })),
                                )
                            }),
                    )
                    .child(page.title()),
            )
            .on_click(cx.listener(move |settings, _, window, cx| {
                settings.select_page(page, window, cx);
            }));

        v_flex()
            .w_full()
            .flex_none()
            .child(item)
            .when(expanded, |column| {
                column.child(
                    h_flex()
                        .w_full()
                        .items_stretch()
                        .child(
                            div()
                                .w(px(CONTROL_H / 2.))
                                .flex_none()
                                .border_r_1()
                                .border_color(rgba(colors.settings_border)),
                        )
                        .child(v_flex().flex_1().min_w_0().children(
                            self.page_contents[&page].section_titles().enumerate().map(
                                |(index, section)| {
                                    self.navigation_section(page, index, section, colors, cx)
                                },
                            ),
                        )),
                )
            })
    }

    fn navigation_section(
        &self,
        page: SettingsPage,
        index: usize,
        section: &'static str,
        colors: &'static theme::Palette,
        cx: &Context<Self>,
    ) -> Button {
        let selected = self.page == page && self.selected_section == Some(index);
        Button::new(SharedString::from(format!("{}-section-{index}", page.id())))
            .debug_selector(move || format!("{}-section-{index}", page.id()))
            .accessibility_label(format!("{}：{section}", page.title()))
            .custom(
                ButtonCustomVariant::new(cx)
                    .foreground(
                        rgb(if selected {
                            colors.panel_text
                        } else {
                            colors.entry_inactive_ink
                        })
                        .into(),
                    )
                    .color(if selected {
                        rgb(colors.row_bg_selected).into()
                    } else {
                        rgba(0).into()
                    })
                    .hover(
                        rgb(if selected {
                            colors.row_bg_selected
                        } else {
                            colors.row_bg_hover
                        })
                        .into(),
                    )
                    .active(rgb(colors.row_bg_selected).into()),
            )
            .selected(selected)
            .w_full()
            .h(px(CONTROL_H))
            .flex_none()
            .pl(px(CONTROL_H / 2. + NAV_ITEM_INSET))
            .pr(px(NAV_ITEM_INSET))
            .rounded(px(NAV_ITEM_INSET))
            .border_0()
            .child(
                h_flex()
                    .w_full()
                    .text_size(px(SETTING_TEXT_SIZE))
                    .line_height(px(SETTING_LINE_H))
                    .child(section),
            )
            .on_click(cx.listener(move |settings, _, window, cx| {
                settings.select_section(page, index, window, cx);
            }))
    }

    fn navigation(&self, colors: &'static theme::Palette, cx: &Context<Self>) -> impl IntoElement {
        v_flex()
            .w(px(NAVIGATION_W))
            .h_full()
            .flex_none()
            .bg(rgb(colors.panel_side_bg))
            .border_r_1()
            .border_color(rgba(colors.settings_border))
            .child(
                v_flex()
                    .flex_none()
                    .px(px(NAV_ITEM_INSET * 3.))
                    .pt(px(NAV_ITEM_INSET * 3.))
                    .pb(px(NAV_ITEM_INSET * 3.))
                    .child(
                        h_flex()
                            .debug_selector(|| "settings-search".into())
                            .h(px(CONTROL_H))
                            .px(px(NAV_ITEM_INSET * 2.))
                            .gap(px(NAV_ITEM_INSET * 2.))
                            .rounded(px(NAV_ITEM_INSET))
                            .border_1()
                            .border_color(rgba(colors.settings_border))
                            .bg(rgb(colors.content_bg))
                            .child(icon(icons::SEARCH).text_color(rgb(colors.panel_label)))
                            .child(
                                Input::new(&self.search)
                                    .aria_label("搜索设置")
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false)
                                    .cleanable(true)
                                    .h_full()
                                    .p_0()
                                    .text_size(px(SETTING_TEXT_SIZE))
                                    .line_height(px(SETTING_LINE_H)),
                            ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .child(scroll_region(
                        v_flex()
                            .id("settings-navigation")
                            .debug_selector(|| "settings-navigation".into())
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.navigation_scroll)
                            .child(
                                v_flex()
                                    .w_full()
                                    .flex_none()
                                    .px(px(NAV_ITEM_INSET * 3.))
                                    .pb(px(INSET))
                                    .children(
                                        SettingsPage::all()
                                            .map(|page| self.navigation_item(page, colors, cx)),
                                    ),
                            ),
                        &self.navigation_scroll,
                        "settings-navigation-scrollbar",
                        "settings-navigation-scrollbar-viewport",
                        colors,
                    )),
            )
    }

    fn search_results(
        &self,
        query: &str,
        colors: &'static theme::Palette,
        cx: &Context<Self>,
    ) -> Div {
        let matches: Vec<_> = SettingsPage::all()
            .filter(|page| page.matches(query))
            .collect();
        v_flex()
            .w_full()
            .gap(px(NAV_ITEM_INSET * 2.))
            .when(matches.is_empty(), |column| {
                column.child(
                    div()
                        .debug_selector(|| "settings-search-empty".into())
                        .py(px(INSET))
                        .text_color(rgb(colors.panel_label))
                        .child("没有找到相关设置"),
                )
            })
            .children(matches.into_iter().map(|page| {
                Button::new(SharedString::from(format!(
                    "settings-search-result-{}",
                    page.id()
                )))
                .debug_selector(move || format!("settings-search-result-{}", page.id()))
                .accessibility_label(format!("打开{}设置", page.title()))
                .custom(
                    ButtonCustomVariant::new(cx)
                        .color(rgba(0).into())
                        .foreground(rgb(colors.panel_text).into())
                        .hover(rgb(colors.row_bg_hover).into())
                        .active(rgb(colors.row_bg_selected).into()),
                )
                .w_full()
                .h_auto()
                .p(px(INSET))
                .rounded(px(NAV_ITEM_INSET))
                .border_b_1()
                .border_color(rgba(colors.settings_border))
                .child(
                    h_flex()
                        .w_full()
                        .gap(px(INSET))
                        .child(icon(page.icon()))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(NAV_ITEM_INSET))
                                .child(div().font_weight(FontWeight::MEDIUM).child(page.title()))
                                .child(
                                    div()
                                        .text_size(px(TEXT_SIZE))
                                        .text_color(rgb(colors.panel_label))
                                        .child(page.description()),
                                ),
                        ),
                )
                .on_click(cx.listener(move |settings, _, window, cx| {
                    settings.select_page(page, window, cx);
                }))
            }))
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        crate::window_shadow::set_border(window, colors.window_border);
        let query = self.search.read(cx).value().to_string();
        let searching = !query.trim().is_empty();
        if let Some(section) = self.pending_section.take().filter(|_| !searching) {
            // 分组先完成本帧布局，再读取锚点，切页时不会使用旧页面的位置。
            self.page_contents[&self.page].scroll_to(section, window, cx);
            let view = cx.entity().downgrade();
            let page = self.page;
            window.on_next_frame(move |_, cx| {
                let _ = view.update(cx, |settings, cx| {
                    if settings.page != page || settings.selected_section != Some(section) {
                        settings.scroll.set_offset(Point::default());
                    }
                    cx.notify();
                });
            });
        }
        let content = v_flex()
            .id("settings-scroll-content")
            .debug_selector(|| "settings-scroll-content".into())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            // 外层留白与内部内容一起滚动，页尾不会被裁掉；大窗口保持同一阅读宽度。
            .child(
                v_flex()
                    .w_full()
                    .flex_none()
                    .px(px(CONTENT_INSET))
                    .pt(px(CONTENT_INSET))
                    .pb(px(CONTENT_INSET * 2.))
                    .items_center()
                    .child(
                        v_flex()
                            .debug_selector(|| "settings-page-column".into())
                            .w_full()
                            .max_w(px(CONTENT_MAX_W))
                            .flex_none()
                            .gap(px(INSET * 1.5))
                            .child(
                                div()
                                    .text_size(px(TEXT_SIZE + NAV_ITEM_INSET))
                                    .line_height(px(INSET * 1.5))
                                    .child(if searching {
                                        "搜索结果"
                                    } else {
                                        self.page.title()
                                    }),
                            )
                            .child(if searching {
                                self.search_results(&query, colors, cx).into_any_element()
                            } else {
                                self.page_contents[&self.page]
                                    .render(colors, cx)
                                    .into_any_element()
                            }),
                    ),
            );

        v_flex()
            .id("settings-window")
            .debug_selector(|| "settings-window".into())
            .size_full()
            .overflow_hidden()
            .bg(rgb(colors.content_bg))
            .text_color(rgb(colors.panel_text))
            .text_size(px(SETTING_TEXT_SIZE))
            .line_height(px(SETTING_LINE_H))
            .child(title_bar::settings_title_bar(window, cx))
            .child(
                h_flex()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(self.navigation(colors, cx))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(scroll_region(
                                content,
                                &self.scroll,
                                "settings-scrollbar",
                                "settings-scrollbar-viewport",
                                colors,
                            )),
                    ),
            )
    }
}

// 留白位于滚动视口外，轨道与内容共用同一高度，拖动仍映射完整的滚动范围。
fn scroll_region(
    content: impl IntoElement,
    scroll: &ScrollHandle,
    id: &'static str,
    viewport_selector: &'static str,
    colors: &'static theme::Palette,
) -> Div {
    v_flex().size_full().py(px(NAV_ITEM_INSET * 2.)).child(
        div()
            .relative()
            .w_full()
            .flex_1()
            .min_h_0()
            .child(content)
            .child(scrollbar::vertical(
                Scrollbar::vertical(scroll)
                    .id(id)
                    .mode(ScrollbarMode::Scrolling)
                    .motion(ScrollbarMotion::default()),
                viewport_selector,
                colors,
            )),
    )
}

fn icon(path: &'static str) -> Icon {
    Icon::empty().path(path).size(px(icons::box_px(path)))
}

#[cfg(test)]
mod tests;
