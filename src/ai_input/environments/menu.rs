//! 搜索框与条目绘制属于弹层，开合、嵌套菜单与焦点恢复沿用组件库。

use gpui_component::{
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
    notification::Notification,
    Side, WindowExt as _,
};

use super::*;
use crate::ai_input::code_page::SETUP_MAX_W;

const ROW_H: f32 = TEXT_LINE_H + NAV_ITEM_INSET * 3.;
const SEARCH_H: f32 = TEXT_LINE_H + NAV_ITEM_INSET * 5.;
const SUBMENU_W: f32 = SETUP_MAX_W * 0.625;

pub(in crate::ai_input) fn environment_menu(
    trigger: impl DropdownMenu,
    anchor: Anchor,
    environments: &Entity<Environments>,
) -> impl IntoElement {
    let environments = environments.clone();
    trigger.dropdown_menu_with_anchor(anchor, move |menu, window, cx| {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索环境…"));
        let source = environments.clone();
        let on_query = cx.subscribe_in(
            &search,
            window,
            move |menu, search, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    menu.rebuild(window, cx, |menu, window, cx| {
                        contents(menu, search.clone(), &source, window, cx)
                    });
                }
            },
        );
        let query = search.clone();
        let on_environments =
            cx.observe_in(&environments, window, move |menu, source, window, cx| {
                let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
                menu.rebuild(window, cx, |menu, window, cx| {
                    contents(menu, query.clone(), &source, window, cx)
                });
                // 发行版读取完成时旧子菜单可能仍聚焦；条目替换后将焦点交回搜索。
                if had_focus {
                    query.focus_handle(cx).focus(window, cx);
                }
            });
        // 订阅跟随这次弹层释放，避免长期环境实体与临时查询相互保留。
        cx.on_release(move |_, _| drop((on_query, on_environments)))
            .detach();
        environments.update(cx, |environments, cx| {
            environments.discover(wsl::installed, cx)
        });

        // DropdownMenu 先取得焦点，再把本次新建的搜索框聚焦；重绘不能反复抢焦点。
        let focus = search.downgrade();
        let owner = cx.entity().downgrade();
        window.defer(cx, move |window, cx| {
            if let (Some(menu), Some(search)) = (owner.upgrade(), focus.upgrade()) {
                if menu.focus_handle(cx).contains_focused(window, cx) {
                    search.focus_handle(cx).focus(window, cx);
                }
            }
        });
        contents(menu, search, &environments, window, cx)
    })
}

fn contents(
    menu: PopupMenu,
    search: Entity<InputState>,
    environments: &Entity<Environments>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let query = search.read(cx).value().trim().to_lowercase();
    let state = environments.read(cx);
    let selected = state.selected.clone();
    let distributions: Vec<_> = state
        .distributions
        .iter()
        .filter(|name| matches_query(&query, &["WSL", name.as_ref()]))
        .cloned()
        .collect();
    let profiles: Vec<_> = state
        .profiles
        .iter()
        .enumerate()
        .filter(|(_, profile)| {
            matches_query(
                &query,
                &[profile.name.as_ref(), profile.target.label().as_ref()],
            )
        })
        .collect();
    let has_profiles = !profiles.is_empty();
    let show_local = matches_query(
        &query,
        &["此计算机", "此电脑", "本地", "This computer", "Local"],
    );
    let show_wsl = query.is_empty() || !distributions.is_empty() || "wsl".contains(&query);
    let wsl_message = if let Some(error) = state.discovery_error.clone() {
        Some(error)
    } else if !state.discovery_finished {
        Some("正在读取 WSL 环境…".into())
    } else if distributions.is_empty() {
        Some("未找到 WSL 发行版".into())
    } else {
        None
    };
    let mut menu = menu
        .shadow(false)
        .min_w(px(SETUP_MAX_W))
        .max_w(px(SETUP_MAX_W))
        .check_side(Side::Right)
        .scrollable(true)
        .max_h((window.bounds().size.height - px(NAV_ITEM_INSET * 8.)).min(px(440.)))
        .item(
            PopupMenuItem::element(move |_, cx| {
                div()
                    .id("code-environment-search")
                    .debug_selector(|| "code-environment-search".into())
                    .w_full()
                    .h(px(SEARCH_H))
                    .flex()
                    .items_center()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        Input::new(&search)
                            .aria_label("搜索环境")
                            .appearance(false)
                            .focus_bordered(false)
                            .w_full()
                            .p_0()
                            .text_size(px(TEXT_SIZE))
                            .line_height(px(TEXT_LINE_H))
                            .text_color(rgb(theme::colors(cx).card_ink)),
                    )
            })
            .disabled(true),
        )
        .separator();

    if show_local {
        menu = menu.label("本地").item(environment_item(
            "code-environment-local".into(),
            "此计算机".into(),
            Some(icons::MONITOR),
            EnvironmentSelection::Computer,
            &selected,
            environments,
            None,
        ));
    }
    if has_profiles {
        if show_local {
            menu = menu.separator();
        }
        menu = menu.label("已保存的环境");
        for (index, profile) in profiles {
            let detail = if profile.variables.is_empty() {
                profile.target.label()
            } else {
                format!(
                    "{} · {} 个变量",
                    profile.target.label(),
                    profile.variables.len()
                )
                .into()
            };
            menu = menu.item(environment_item(
                format!("code-environment-profile-{index}").into(),
                profile.name.clone(),
                Some(profile.target.icon()),
                EnvironmentSelection::Profile(index),
                &selected,
                environments,
                Some(detail),
            ));
        }
    }
    if show_wsl {
        if show_local || has_profiles {
            menu = menu.separator();
        }
        let source = environments.clone();
        menu = menu.submenu("WSL", window, cx, move |menu, _, _| {
            let mut menu = menu
                .shadow(false)
                .min_w(px(SUBMENU_W))
                .max_w(px(SUBMENU_W))
                .scrollable(true)
                .check_side(Side::Right);
            if let Some(message) = &wsl_message {
                menu = menu.label(message.clone());
            }
            for name in &distributions {
                menu = menu.item(environment_item(
                    format!("code-wsl-{name}").into(),
                    name.clone(),
                    None,
                    EnvironmentSelection::Wsl(name.clone()),
                    &selected,
                    &source,
                    None,
                ));
            }
            menu
        });
    }
    if !show_local && !show_wsl && !has_profiles {
        menu = menu.item(
            PopupMenuItem::element(|_, cx| {
                div()
                    .debug_selector(|| "code-environment-empty".into())
                    .w_full()
                    .py(px(NAV_ITEM_INSET))
                    .text_color(rgb(theme::colors(cx).panel_label))
                    .child("没有找到环境")
            })
            .disabled(true),
        );
    }
    let source = environments.downgrade();
    menu.separator().item(
        PopupMenuItem::element(|_, cx| {
            row("code-environment-new".into(), "新建环境".into(), cx)
                .child(menu_icon(icons::PLUS_ATTACHMENT))
                .child("新建环境")
        })
        .on_click(move |_, window, cx| {
            // 等菜单先归还焦点；弹窗随后取得焦点并接管 Esc。
            let source = source.clone();
            window.defer(cx, move |window, cx| {
                create_dialog::open(source, window, cx)
            });
        }),
    )
}

fn matches_query(query: &str, fields: &[&str]) -> bool {
    query.is_empty()
        || fields
            .iter()
            .any(|field| field.to_lowercase().contains(query))
}

fn environment_item(
    id: SharedString,
    label: SharedString,
    leading_icon: Option<&'static str>,
    selection: EnvironmentSelection,
    selected: &EnvironmentSelection,
    environments: &Entity<Environments>,
    detail: Option<SharedString>,
) -> PopupMenuItem {
    let checked = &selection == selected;
    let environments = environments.downgrade();
    PopupMenuItem::element(move |_, cx| {
        row(id.clone(), label.clone(), cx)
            .aria_selected(checked)
            .when_some(leading_icon, |row, path| row.child(menu_icon(path)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(label.clone()),
            )
            .when_some(detail.clone(), |row, detail| {
                row.child(
                    div()
                        .max_w(px(SUBMENU_W / 2.))
                        .text_color(rgb(theme::colors(cx).panel_label))
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(detail),
                )
            })
            .when(checked, |row| {
                row.child(
                    div()
                        .debug_selector(|| "code-environment-selected-check".into())
                        .flex_none()
                        .child(
                            Icon::empty()
                                .path(icons::CHECK)
                                .size(px(icons::box_px(icons::CHECK)))
                                .text_color(rgb(theme::colors(cx).environment_check)),
                        ),
                )
            })
    })
    .on_click(move |_, window, cx| {
        if let Ok(result) = environments.update(cx, |environments, cx| {
            environments.select(selection.clone(), cx)
        }) {
            window
                .spawn(cx, async move |cx| {
                    if let Err(message) = result.await {
                        _ = cx.update(|window, cx| {
                            window.push_notification(Notification::error(message), cx)
                        });
                    }
                })
                .detach();
        }
    })
}

fn row(id: SharedString, label: SharedString, cx: &App) -> Stateful<Div> {
    let selector = id.clone();
    h_flex()
        .id(id)
        .debug_selector(move || selector.to_string())
        .role(Role::MenuItem)
        .aria_label(label)
        .w_full()
        .min_w_0()
        .min_h(px(ROW_H))
        .gap(px(NAV_ITEM_INSET * 2.))
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE_H))
        .text_color(rgb(theme::colors(cx).card_ink))
}

fn menu_icon(path: &'static str) -> impl IntoElement {
    h_flex()
        .size(px(icons::box_px(icons::MONITOR)))
        .justify_center()
        .flex_none()
        .child(Icon::empty().path(path).size(px(icons::box_px(path))))
}
