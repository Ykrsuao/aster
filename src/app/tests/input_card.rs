//! 输入卡的尺寸:宽度上限、竖向节奏与用户点名的总高,以及字标与卡片的净距。

use super::*;

#[gpui::test]
fn attachment_uses_the_new_chat_plus_in_both_modes(cx: &mut TestAppContext) {
    let (_, mut cx) = open_app(cx);
    settle(&mut cx);
    let new_chat = bounds(&mut cx, "panel-entry-new-chat-icon");
    for mode in ["panel-mode-work", "panel-mode-code"] {
        let blank = bounds(&mut cx, "primary-body").center();
        cx.simulate_mouse_move(blank, None, Modifiers::none());
        settle(&mut cx);
        click_control(&mut cx, mode);
        settle(&mut cx);
        let icon = bounds(&mut cx, "attachment-icon");
        let hit = bounds(&mut cx, crate::assets::icons::PLUS_ATTACHMENT);
        assert_eq!(icon.size, new_chat.size);
        assert_eq!(icon.size, size(px(12.), px(12.)));
        assert_eq!(hit.size, size(px(26.), px(26.)));
        assert_eq!(icon.center(), hit.center());
        let send = bounds(&mut cx, "send-button");
        assert_eq!(send.size, hit.size);
        cx.simulate_mouse_move(hit.center(), None, Modifiers::none());
        wait(&mut cx, 32);
        let hit = bounds(&mut cx, crate::assets::icons::PLUS_ATTACHMENT);
        let send = bounds(&mut cx, "send-button");
        cx.update(|window, cx| {
            let colors = crate::theme::colors(cx);
            let scale = window.scale_factor();
            let quads = window.painted_quads();
            for (control, background) in [(hit, colors.card_bg_hover), (send, colors.send_empty_bg)]
            {
                let quad = quads
                    .iter()
                    .find(|quad| {
                        quad.bounds == control.scale(scale)
                            && quad.background == gpui::rgb(background).into()
                            && quad.corner_radii.top_left > px(0.).scale(scale)
                    })
                    .expect("附件悬停与发送按钮应绘制各自的底色");
                for radius in [
                    quad.corner_radii.top_left,
                    quad.corner_radii.top_right,
                    quad.corner_radii.bottom_left,
                    quad.corner_radii.bottom_right,
                ] {
                    assert_eq!(
                        radius,
                        (control.size.width / 2.).scale(scale),
                        "附件悬停与发送按钮应绘制成完整圆形"
                    );
                }
            }
        });
    }
}

/// 图标、名称、箭头和内衬都触发整组胶囊；移开后恢复透明，反馈不改变布局。
#[gpui::test]
fn tray_controls_show_capsules_only_while_hovered(cx: &mut TestAppContext) {
    let (_, mut cx) = open_app(cx);
    settle(&mut cx);
    let controls = [
        (
            "project-tray-computer",
            [
                "project-tray-computer-icon",
                "project-tray-computer-text",
                "project-tray-computer-chevron",
            ],
        ),
        (
            "project-tray-hit",
            [
                "project-tray-icon",
                "project-tray-text",
                "project-tray-folder-chevron",
            ],
        ),
    ];
    let initial_bounds = controls.map(|(selector, _)| bounds(&mut cx, selector));
    assert!(initial_bounds[0].right() <= initial_bounds[1].left());
    for (selector, children) in controls {
        let hit = bounds(&mut cx, selector);
        let mut targets = children
            .map(|child| bounds(&mut cx, child).center())
            .to_vec();
        targets.push(point(hit.left() + px(2.), hit.center().y));
        targets.push(point(hit.right() - px(2.), hit.center().y));
        for target in targets {
            cx.simulate_mouse_move(target, None, Modifiers::none());
            wait(&mut cx, 32);
            cx.update(|window, cx| {
                let scale = window.scale_factor();
                let colors = crate::theme::colors(cx);
                let quads = window.painted_quads();
                for (index, (control, _)) in controls.into_iter().enumerate() {
                    let radius = (initial_bounds[index].size.height / 2.).scale(scale);
                    let quad = quads.iter().find(|quad| {
                        quad.bounds == initial_bounds[index].scale(scale)
                            && quad.background == gpui::rgb(colors.row_bg_hover).into()
                            && [
                                quad.corner_radii.top_left,
                                quad.corner_radii.top_right,
                                quad.corner_radii.bottom_left,
                                quad.corner_radii.bottom_right,
                            ]
                            .into_iter()
                            .all(|actual| actual == radius)
                    });
                    if control == selector {
                        let quad = quad.expect("悬停图标、文字、箭头或内衬时都应绘制胶囊底框");
                        assert_eq!(
                            quad.corner_radii.top_left,
                            radius,
                            "胶囊两端应为完整半圆: {selector} at {target:?}, hit {hit:?}, quad {quad:?}"
                        );
                    } else {
                        assert!(quad.is_none(), "悬停反馈只属于当前入口");
                    }
                }
            });
        }
    }
    let blank = bounds(&mut cx, "primary-body").center();
    cx.simulate_mouse_move(blank, None, Modifiers::none());
    wait(&mut cx, 32);
    for (index, (selector, _)) in controls.into_iter().enumerate() {
        assert_eq!(bounds(&mut cx, selector), initial_bounds[index]);
    }
    cx.update(|window, cx| {
        let colors = crate::theme::colors(cx);
        let scale = window.scale_factor();
        assert!(window.painted_quads().iter().all(|quad| {
            !initial_bounds.iter().any(|hit| {
                quad.bounds == hit.scale(scale)
                    && quad.background == gpui::rgb(colors.row_bg_hover).into()
                    && [
                        quad.corner_radii.top_left,
                        quad.corner_radii.top_right,
                        quad.corner_radii.bottom_left,
                        quad.corner_radii.bottom_right,
                    ]
                    .into_iter()
                    .all(|actual| actual == (hit.size.height / 2.).scale(scale))
            })
        }));
    });
}

/// 将真正装载的 SVG 描边轮廓映射到布局位置，避免只验证图标盒却漏掉内部留白。
fn icon_ink_center_y(icon: Bounds<Pixels>, path: &str) -> Pixels {
    use gpui::AssetSource as _;

    let data = crate::assets::Assets.load(path).unwrap().unwrap();
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).unwrap();
    let ink = tree.root().abs_stroke_bounding_box();
    let scale = f32::from(icon.size.height) / tree.size().height();
    icon.top() + px((ink.top() + ink.bottom()) / 2. * scale)
}

fn assert_code_card_is_docked(cx: &mut VisualTestContext) {
    let card = bounds(cx, "input-card");
    let surface = bounds(cx, "input-card-surface");
    let model = bounds(cx, "model-selector");
    let content = bounds(cx, "primary-body");
    assert!(cx.debug_bounds("project-tray").is_none());
    assert!(cx.debug_bounds("project-picker").is_none());
    assert_eq!(card.origin, surface.origin);
    assert_eq!(card.size.width, surface.size.width);
    assert!(
        model.top() > surface.bottom(),
        "Code 模型选择应在卡面外下方"
    );
    let model_row = bounds(cx, "code-model-row");
    let editor = bounds(cx, "input-card-editor");
    let attachment = bounds(cx, crate::assets::icons::PLUS_ATTACHMENT);
    let monitor = bounds(cx, "code-monitor-icon");
    let environment = bounds(cx, "code-environment-picker");
    let folder = bounds(cx, "code-folder-picker");
    let send = bounds(cx, "send-button");
    assert_eq!(model_row.bottom(), card.bottom());
    assert_eq!(model.right(), send.right());
    assert!(environment.right() <= folder.left());
    assert!(folder.right() < model.left(), "目录入口不能挤进模型文字");
    assert!(
        monitor.top() > surface.bottom(),
        "显示器图标应放在卡面外下方"
    );
    assert_eq!(
        monitor.center().x,
        attachment.center().x,
        "显示器图标应位于附件按钮正下方"
    );
    assert_eq!(
        monitor.size,
        size(
            px(crate::assets::icons::box_px(crate::assets::icons::MONITOR)),
            px(crate::assets::icons::box_px(crate::assets::icons::MONITOR)),
        ),
        "Code 显示器图标应按登记的 13px 奇数盒绘制"
    );
    let monitor_ink = icon_ink_center_y(monitor, crate::assets::icons::MONITOR);
    let folder_ink = icon_ink_center_y(
        bounds(cx, "code-folder-picker-icon"),
        crate::assets::icons::FOLDER_TRAY,
    );
    // 比较可见轮廓，允许栅格与布局取整带来的半像素差。
    assert!(
        (monitor_ink - folder_ink).abs() <= px(0.5),
        "显示器与文件夹的可见轮廓应对齐:显示器 {monitor_ink:?},文件夹 {folder_ink:?}"
    );
    assert!(editor.left() > attachment.right());
    assert!(editor.right() < send.left());
    assert!(editor.top() > surface.top() && editor.bottom() < surface.bottom());
    assert_eq!(attachment.center().y, send.center().y);
    assert_eq!(card.center().x, content.center().x);
    assert_eq!(
        content.bottom() - card.bottom(),
        px(crate::ai_input::CODE_CARD_BOTTOM_GAP),
        "Code 输入区应跟随主区底边,不受卡片高度影响"
    );
    assert!(card.top() > content.top());
    assert!(cx.debug_bounds("aster-wordmark").is_none());
    assert!(cx.debug_bounds("aster-wordmark-logo").is_none());
}

/// Code 在两侧按钮之间输入,模型选择位于卡外下方;回 Work 恢复托盘及原有位置。
#[gpui::test]
fn code_mode_docks_the_card_without_a_tray_and_restores_work(cx: &mut TestAppContext) {
    let (_app, mut cx) = open_app(cx);
    settle(&mut cx);
    let work_card = bounds(&mut cx, "input-card");
    let work_surface = bounds(&mut cx, "input-card-surface");
    let work_computer = bounds(&mut cx, "project-tray-computer-icon");
    let work_computer_text = bounds(&mut cx, "project-tray-computer-text");
    let wordmark = bounds(&mut cx, "aster-wordmark");
    assert!(cx.debug_bounds("code-monitor-icon").is_none());

    click_control(&mut cx, "panel-mode-code");
    wait(&mut cx, 32);
    assert_code_card_is_docked(&mut cx);
    let code_card = bounds(&mut cx, "input-card");
    assert_eq!(code_card.size.width, work_card.size.width);
    let code_computer = bounds(&mut cx, "code-monitor-icon");
    let code_computer_text = bounds(&mut cx, "code-current-environment");
    assert_eq!(work_computer.size, code_computer.size);
    assert_eq!(work_computer_text.size, code_computer_text.size);
    assert_eq!(
        bounds(&mut cx, "input-card-surface").size.height,
        px(52.),
        "Code 单行卡面只容纳同行输入与两侧按钮"
    );
    assert_eq!(
        bounds(&mut cx, "input-card-editor").center().y,
        bounds(&mut cx, "send-button").center().y,
        "单行文字应与附件、发送按钮同行居中"
    );
    let surface = bounds(&mut cx, "input-card-surface");
    cx.update(|window, _| {
        let surface = surface.scale(window.scale_factor());
        assert!(
            window.painted_quads().iter().any(|quad| {
                quad.border_color
                    == gpui::rgba(crate::theme::LIGHT.input_card_border)
                        .opacity(0.75)
                        .into()
                    // 中央入口共用描边色，必须核对底部输入卡本身。
                    && quad.bounds == surface
            }),
            "独立卡面须自行绘制完整描边"
        );
    });

    click_control(&mut cx, "panel-mode-work");
    wait(&mut cx, 32);
    assert_eq!(bounds(&mut cx, "input-card"), work_card);
    assert_eq!(bounds(&mut cx, "project-tray"), work_card);
    assert_eq!(bounds(&mut cx, "aster-wordmark"), wordmark);
    assert!(bounds(&mut cx, "model-selector").bottom() < work_surface.bottom());
    assert!(cx.debug_bounds("code-model-row").is_none());
    assert!(cx.debug_bounds("code-monitor-icon").is_none());
    assert!(cx.debug_bounds("code-setup").is_none());
    assert!(cx.debug_bounds("code-page-header").is_none());
}

/// 长目录、多行草稿和最小窗口共同出现时，中央入口与底部工具栏仍各自留在可用区域内。
#[gpui::test]
fn code_setup_stays_above_the_composer_with_a_long_folder(cx: &mut TestAppContext) {
    let chosen = std::env::temp_dir().join("用于检查窄窗口截断的工作文件夹名称".repeat(6));
    let project = cx.new(move |_| {
        Project::with_picker(Box::new(move |_, _, _| {
            let chosen = chosen.clone();
            Box::pin(async move { PickOutcome::Chosen(chosen) })
        }))
    });
    let (_, mut cx) = app_with_project(cx, project);
    click_control(&mut cx, "panel-mode-code");
    settle(&mut cx);
    click_control(&mut cx, "code-setup-folder");
    click_control(&mut cx, "input-card-editor");
    cx.simulate_input("第一行\n第二行\n第三行\n第四行\n第五行\n第六行\n第七行\n第八行");

    for mode in [
        gpui_component::ThemeMode::Light,
        gpui_component::ThemeMode::Dark,
    ] {
        cx.update(|_, cx| crate::theme::apply(mode, cx));
        for (width, height) in [(1600., 900.), (1000., 700.), (800., 600.)] {
            cx.simulate_resize(size(px(width), px(height)));
            settle(&mut cx);
            assert_code_card_is_docked(&mut cx);
            let setup = bounds(&mut cx, "code-setup");
            let area = bounds(&mut cx, "code-setup-area");
            let card = bounds(&mut cx, "input-card");
            let header = bounds(&mut cx, "code-page-header");
            let selected = bounds(&mut cx, "code-selected-folder");
            let name = bounds(&mut cx, "code-selected-folder-label");
            let folder = bounds(&mut cx, "code-folder-picker");
            let folder_name = bounds(&mut cx, "code-folder-picker-label");
            assert!(setup.top() >= header.bottom());
            assert!(setup.bottom() < card.top());
            assert_eq!(setup.center().x, card.center().x);
            assert!((setup.center().y - area.center().y).abs() <= px(0.5));
            assert!(setup.left() >= card.left() && setup.right() <= card.right());
            assert!(name.left() > selected.left() && name.right() < selected.right());
            assert!(folder_name.left() >= folder.left() && folder_name.right() <= folder.right());
        }
    }
}

#[gpui::test]
fn a_long_environment_keeps_the_folder_control_usable_at_minimum_width(cx: &mut TestAppContext) {
    let (_, mut cx) = open_app(cx);
    cx.update(|window, _| window.activate_window());
    for id in [
        "panel-mode-code",
        "code-setup-environment",
        "code-environment-new",
        "code-environment-name",
    ] {
        click_control(&mut cx, id);
        wait(&mut cx, 32);
    }
    cx.simulate_input("用于检查窄窗口下环境和工作文件夹名称相互挤压的构建环境");
    wait(&mut cx, 32);
    click_control(&mut cx, "code-environment-create");
    wait(&mut cx, 32);
    let start = begin_sidebar_drag(&mut cx);
    let end = point(start.x + px(crate::resize_drag::MAX_W), start.y);
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    cx.simulate_resize(size(px(crate::ai_input::MIN_WINDOW_W), px(600.)));
    settle(&mut cx);

    let environment = bounds(&mut cx, "code-environment-picker");
    let name = bounds(&mut cx, "code-current-environment");
    let folder = bounds(&mut cx, "code-folder-picker");
    let icon = bounds(&mut cx, "code-folder-picker-icon");
    let label = bounds(&mut cx, "code-folder-picker-label");
    let model = bounds(&mut cx, "model-selector");
    assert!(name.size.width > px(0.) && name.right() <= environment.right());
    assert!(
        environment.right() <= folder.left() && folder.right() <= model.left(),
        "{environment:?} {name:?} {folder:?} {model:?}"
    );
    assert!(icon.left() >= folder.left() && icon.right() < label.left());
    assert!(label.size.width >= px(crate::chrome::TEXT_SIZE) && label.right() <= folder.right());
}

/// 多行草稿向上撑高,切模式后仍保留;窗口缩小时继续贴住当前主区底部。
#[gpui::test]
fn code_drafts_grow_upward_and_stay_docked_after_layout_changes(cx: &mut TestAppContext) {
    let (_app, mut cx) = open_app(cx);
    settle(&mut cx);
    let work_single_height = bounds(&mut cx, "input-card-surface").size.height;
    click_control(&mut cx, "panel-mode-code");
    wait(&mut cx, 32);
    let empty_card = bounds(&mut cx, "input-card");
    let code_single_height = bounds(&mut cx, "input-card-surface").size.height;
    click_control(&mut cx, "input-card-editor");
    let draft = "第一行\n第二行\n第三行\n第四行\n第五行\n第六行\n第七行\n第八行";
    cx.simulate_input(draft);
    wait(&mut cx, 32);
    let tall_card = bounds(&mut cx, "input-card");
    assert!(tall_card.size.height > empty_card.size.height);
    assert_eq!(tall_card.bottom(), empty_card.bottom());
    assert_code_card_is_docked(&mut cx);

    for (mode, single_height) in [
        ("panel-mode-work", work_single_height),
        ("panel-mode-code", code_single_height),
    ] {
        click_control(&mut cx, mode);
        wait(&mut cx, 32);
        assert_eq!(
            bounds(&mut cx, "input-card-surface").size.height - single_height,
            tall_card.size.height - empty_card.size.height,
            "切换模式只改变布局,已有多行草稿的增高量应保持一致"
        );
        click_control(&mut cx, "input-card-editor");
        cx.simulate_keystrokes("ctrl-a ctrl-c");
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some(draft),
            "切换模式后应能从输入框复制出原来的完整草稿"
        );
    }

    cx.simulate_resize(size(px(crate::ai_input::MIN_WINDOW_W), px(600.)));
    wait(&mut cx, 32);
    assert_code_card_is_docked(&mut cx);
    let card = bounds(&mut cx, "input-card");
    let content = bounds(&mut cx, "content");
    assert!(card.size.width >= px(CARD_MIN_W));
    assert!(card.left() > content.left() && card.right() < content.right());

    let send = bounds(&mut cx, "send-button");
    cx.simulate_click(send.center(), Modifiers::none());
    wait(&mut cx, 32);
    assert_eq!(
        bounds(&mut cx, "input-card-surface").size.height,
        code_single_height,
        "暂未接入后端时，Code 发送只清空草稿并恢复单行高度"
    );
    assert_code_card_is_docked(&mut cx);
}

/// 输入卡在**够宽的主内容**里必须停在 `CARD_MAX_W` 上,且不早不晚正好是这个数。
///
/// 上限是输入卡宽度的唯一来源(`flex_1` + `max_w`,纸更窄才收窄),所以「卡看起来多宽」
/// 这件事只能在这里量。2026-09-19 用户四次要求调整时改的都是这个常量
/// (760 → 700 → 600 → 650 → 680,最后一步是用户直接报的数),之前它没有测试守着——
/// 只断言卡片**位置**不越界的那类测试,把上限调到 1000 照样全绿。
///
/// 断言写成「等于常量」而不是「等于 680」:测试不该复述字面量,常量再动一次时
/// 这条测试要继续有意义。
///
/// 变异验证(把常量改成 900 看它红不红)顺带暴露了上限**不是**卡片宽度的唯一约束:
/// 900 时实测卡片 864,那时接管的是「主内容宽 − 两侧 `CARD_MARGIN`」。所以上限一旦
/// 抬到那附近,这条测试报出的 left 会小于常量——那是上游约束踩住了,不是夹具坏了;
/// 看到 `left: 864px / right: 900px` 就往那个方向读,别去改夹具。
#[gpui::test]
fn the_input_card_stops_at_its_width_cap(cx: &mut TestAppContext) {
    let (_app, mut cx) = open_app(cx);
    settle(&mut cx);
    let card = bounds(&mut cx, "input-card");
    assert_eq!(
        card.size.width,
        px(crate::ai_input::CARD_MAX_W),
        "卡片没有停在宽度上限上——纸够宽时它就该是这个宽度"
    );
}

/// 输入卡的总高必须等于它自己那套竖向节奏的加法,一项不多一项不少。
///
/// 2026-09-19 用户要求「高度矮一点点」时才补的这条:在此之前竖向节奏只写在
/// `ai_input.rs` 的注释里,既不是常量也没测试——改高度得先对注释反推总高是哪几段
/// 加起来,改完也没人告诉你总高变了多少。横向的上限早有常量 + 测试,竖向一直裸着。
///
/// 加法逐项:顶留白 + 文本行 + **文本下方余量**(唯一的弹性段)+ 图标行 + 卡底留白,
/// 再各加一条上下 1px 描边,加上独立的托盘底部空间(`TRAY_BOTTOM_H`)。
/// 每一段都从 `ai_input` 的常量取,"2" 是上下两条描边。
///
/// 这里**不再**重复断言「加法 == `CARD_TOTAL_H`」:那条已由 `ai_input.rs` 的
/// `const _: () = assert!(...)` 在编译期守住,重复一遍只是第二个真相来源。
/// 这里只守「渲染出来的卡高 == 加法」。
///
/// **变异验证要断的是接线,不是常量值**:把 `CARD_TEXT_SLACK` 从 26 改成 40,这条
/// 测试照样绿——常量同时出现在「渲染」和「加法」两侧,调它等于把尺子一起挪了,
/// 它守不住「用户报的高度」是否等于设计的高度(那件事归编译期自检 +
/// `the_input_card_stays_the_height_the_user_asked_for`)。真正会红的是**接线断掉**:
/// 把 `.pb(px(CARD_TEXT_SLACK))` 写成 `.pb(px(CARD_TEXT_SLACK + 10.))`,实测比加法多 10,
/// 立刻红。所以这条测试守的是「加法与渲染用的是同一组数」,不是「这个数是几」——
/// 想改卡高就改常量,想抓「改了没接上」就靠这条。
#[gpui::test]
fn the_input_card_height_follows_its_rhythm(cx: &mut TestAppContext) {
    use crate::ai_input::{
        CARD_BOTTOM_PAD, CARD_ICON_ROW_H, CARD_LINE_H, CARD_TEXT_SLACK, CARD_TOP_PAD,
        TRAY_BOTTOM_H, TRAY_INSET,
    };
    let (_app, mut cx) = open_app(cx);
    settle(&mut cx);
    let card = bounds(&mut cx, "input-card");
    let expected = CARD_TOP_PAD
        + CARD_LINE_H
        + CARD_TEXT_SLACK
        + CARD_ICON_ROW_H
        + CARD_BOTTOM_PAD
        + 2.
        + TRAY_BOTTOM_H
        + TRAY_INSET
        + 2.;
    assert_eq!(
        card.size.height,
        px(expected),
        "卡高与竖向节奏对不上——某一段改了但没同步进这条加法(实测 {} ,加法 {})",
        f32::from(card.size.height),
        expected
    );
    // 托盘四周包住内缩后的卡面,目录选择入口直接占用顶部留出的空间。
    let tray = bounds(&mut cx, "project-tray");
    let surface = bounds(&mut cx, "input-card-surface");
    let send = bounds(&mut cx, "send-button");
    let model = bounds(&mut cx, "model-selector");
    let attachment = bounds(&mut cx, crate::assets::icons::PLUS_ATTACHMENT);
    assert_eq!(
        surface.right() - send.right(),
        surface.bottom() - send.bottom(),
        "Work 发送按钮与卡面右边、底边应等距"
    );
    assert_eq!(
        model.left() - attachment.right(),
        px(12.),
        "Work 默认模型应紧跟在添加附件右侧，留出悬停圆框后的间距"
    );
    assert!(model.right() < send.left());
    assert!((model.center().y - attachment.center().y).abs() <= px(0.5));
    let picker = bounds(&mut cx, "project-picker");
    let hit = bounds(&mut cx, "project-tray-hit");
    let folder = bounds(&mut cx, "project-tray-icon");
    let computer = bounds(&mut cx, "project-tray-computer-icon");
    let computer_text = bounds(&mut cx, "project-tray-computer-text");
    let folder_text = bounds(&mut cx, "project-tray-text");
    let computer_chevron = bounds(&mut cx, "project-tray-computer-chevron");
    let folder_chevron = bounds(&mut cx, "project-tray-folder-chevron");
    // 4px 内缩再加托盘的 1px 描边占位，左右与底部保持相同间距。
    let rim = px(5.);
    assert_eq!(tray, card);
    assert_eq!(picker.top(), tray.top() + px(1.));
    assert_eq!(surface.top(), picker.bottom());
    assert_eq!(tray.bottom() - surface.bottom(), rim);
    assert_eq!(surface.left() - tray.left(), rim);
    assert_eq!(tray.right() - surface.right(), rim);
    assert!(picker.left() >= tray.left());
    assert!(picker.right() <= tray.right());
    assert_eq!(picker.size.height, px(43.), "托盘顶部目录区应为 43px 高");
    assert_eq!(hit.size.height, px(27.), "悬停胶囊应比原高度略高");
    assert_eq!(
        tray.size.height,
        surface.size.height + picker.size.height + px(TRAY_INSET + 2.)
    );
    assert_eq!(hit.center().y, picker.center().y);
    assert_eq!(computer_text.center().y, picker.center().y);
    assert_eq!(folder_text.center().y, picker.center().y);
    let computer_ink = icon_ink_center_y(computer, crate::assets::icons::MONITOR);
    let folder_ink = icon_ink_center_y(folder, crate::assets::icons::FOLDER_TRAY);
    assert!(
        (computer_ink - folder_ink).abs() <= px(0.05),
        "托盘显示器与文件夹的可见轮廓应在同一水平线上:显示器 {computer_ink:?},文件夹 {folder_ink:?}"
    );
    for (icon, path, ink_center) in [
        (computer, crate::assets::icons::MONITOR, computer_ink),
        (folder, crate::assets::icons::FOLDER_TRAY, folder_ink),
    ] {
        assert!(
            (icon.center().y - picker.center().y).abs() <= px(0.5),
            "图标在托盘顶行居中时，只允许布局取整带来的半像素差"
        );
        assert!(
            // SVG 解析含浮点误差，留 0.05px 数值余量。
            (ink_center - picker.center().y).abs() <= px(0.05),
            "托盘图标应在顶行垂直居中: {path}, 图形中线 {ink_center:?}, 顶行中线 {:?}",
            picker.center().y
        );
    }
    assert!(cx.debug_bounds("project-tray-info").is_none());
    assert!(hit.top() > picker.top());
    assert!(hit.bottom() < picker.bottom());
    assert_eq!(
        computer.center().x,
        attachment.center().x,
        "电脑与附件图标应当上下共用同一条中心线"
    );
    assert_eq!(
        computer.size,
        size(
            px(crate::assets::icons::box_px(crate::assets::icons::MONITOR)),
            px(crate::assets::icons::box_px(crate::assets::icons::MONITOR)),
        ),
        "托盘显示器图标应按登记的 13px 奇数盒绘制"
    );
    assert_eq!(
        folder.size,
        size(
            px(crate::assets::icons::box_px(
                crate::assets::icons::FOLDER_TRAY
            )),
            px(crate::assets::icons::box_px(
                crate::assets::icons::FOLDER_TRAY
            )),
        ),
        "托盘文件夹图标应按登记的 14px 盒绘制"
    );
    assert_eq!(computer_text.left() - computer.right(), px(6.));
    assert_eq!(folder_text.left() - folder.right(), px(6.));
    let chevron_side = px(crate::assets::icons::box_px(
        crate::assets::icons::CHEVRON_DOWN,
    ));
    for (text, chevron) in [
        (computer_text, computer_chevron),
        (folder_text, folder_chevron),
    ] {
        assert_eq!(chevron.size, size(chevron_side, chevron_side));
        assert_eq!(chevron.left() - text.right(), px(4.));
        assert!((chevron.center().y - picker.center().y).abs() <= px(0.5));
    }
    assert!(computer_text.right() <= hit.left());
    assert!(computer.right() < folder.left());
}

/// 卡高必须等于**用户点名的那个总高**(`CARD_TOTAL_H`),而不是「各段加起来是它自己」。
///
/// 与 `the_input_card_height_follows_its_rhythm` 的分工:那条守「渲染与加法用的是同一组数」,
/// 这条守「渲染出来的就是用户要的那个数」。前者不能替代这条——把行高从 23 改成 30,
/// 渲染和加法会一起漂,前者照样绿,而用户要的 151 已经没了。反过来这条也替代不了前者:
/// 常量对得上而接线掉了(`pb` 用了别的值)时,只有前者会红。
///
/// (成分之间「加法 == 总高」那一层不在这里也不在前者,已提到 `ai_input.rs` 的
/// `const _: () = assert!(...)`,**编译期**就拦。)
///
/// 用户 2026-09-19 直接报的数是 135(上一档 132、再上一档 140),2026-10-28 按「高一些」
/// 升到 143、「再高一些」升到 151,所以这里断言的是需求,不是巧合。要改它,先有用户的新要求。
#[gpui::test]
fn the_input_card_stays_the_height_the_user_asked_for(cx: &mut TestAppContext) {
    let (_app, mut cx) = open_app(cx);
    settle(&mut cx);
    let card = bounds(&mut cx, "input-card");
    assert_eq!(
        card.size.height,
        px(crate::ai_input::CARD_TOTAL_H),
        "卡高不是用户点名的那个数了(实测 {},要求 {})——某一段被单独调过,\
         或者新加了一段没并进总高",
        f32::from(card.size.height),
        crate::ai_input::CARD_TOTAL_H
    );
}

/// 长文件夹名在电脑标识之后中段打点，缩窗也不挤走固定内容或越过托盘内衬。
///
/// 点击组曾用外边距让出衬距再叠 `max_w_full`:百分比上限不扣外边距,长名字把组推出
/// 托盘右缘一个衬距,文字压过描边、点击区伸到托盘外。
#[gpui::test]
fn a_long_folder_name_stays_inside_the_tray(cx: &mut TestAppContext) {
    let folder = std::env::temp_dir().join(format!(
        "aster-tray-{}-{}",
        std::process::id(),
        "很长的工作文件夹名称".repeat(12)
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let project = cx.new(|_| Project::new());
    let (_app, mut cx) = app_with_project(cx, project.clone());
    project.update(&mut cx, |project, cx| project.restore(folder.clone(), cx));
    settle(&mut cx);
    std::fs::remove_dir(&folder).ok();
    for (width, height) in [(1600., 900.), (1000., 700.), (800., 600.)] {
        cx.simulate_resize(size(px(width), px(height)));
        settle(&mut cx);
        let tray = bounds(&mut cx, "project-tray");
        let computer = bounds(&mut cx, "project-tray-computer");
        let monitor = bounds(&mut cx, "project-tray-computer-icon");
        let computer_text = bounds(&mut cx, "project-tray-computer-text");
        let hit = bounds(&mut cx, "project-tray-hit");
        let icon = bounds(&mut cx, "project-tray-icon");
        let text = bounds(&mut cx, "project-tray-text");
        let chevron = bounds(&mut cx, "project-tray-folder-chevron");
        let attachment = bounds(&mut cx, crate::assets::icons::PLUS_ATTACHMENT);
        let inset = px(crate::ai_input::TRAY_HIT_HORIZONTAL_PAD);
        assert!(computer.left() > tray.left());
        assert_eq!(monitor.center().x, attachment.center().x);
        assert_eq!(
            monitor.size,
            size(
                px(crate::assets::icons::box_px(crate::assets::icons::MONITOR)),
                px(crate::assets::icons::box_px(crate::assets::icons::MONITOR)),
            )
        );
        assert_eq!(
            icon.size,
            size(
                px(crate::assets::icons::box_px(
                    crate::assets::icons::FOLDER_TRAY
                )),
                px(crate::assets::icons::box_px(
                    crate::assets::icons::FOLDER_TRAY
                )),
            )
        );
        assert_eq!(computer_text.left() - monitor.right(), px(6.));
        assert!(computer.right() <= hit.left());
        assert_eq!(icon.left(), hit.left() + inset);
        assert!(hit.right() <= tray.right() - px(20.));
        assert!(text.size.width > px(0.));
        assert_eq!(chevron.left() - text.right(), px(4.));
        let chevron_side = px(crate::assets::icons::box_px(
            crate::assets::icons::CHEVRON_DOWN,
        ));
        assert_eq!(chevron.size, size(chevron_side, chevron_side));
        assert!(chevron.right() <= hit.right() - inset);
        assert!(cx.debug_bounds("project-tray-info").is_none());
    }
}

/// 字标位于输入卡上方弹性区并与输入卡中线对齐，输入卡按底部悬浮留白定位，缩窗不裁出底边。
/// 标语宽度随系统字体而变,这里不量。
#[gpui::test]
fn the_wordmark_keeps_its_size_and_clearance_above_the_input_card(cx: &mut TestAppContext) {
    use crate::wordmark::{LOGO_H, LOGO_W, WORDMARK_H};
    let (_app, mut cx) = open_app(cx);
    settle(&mut cx);
    let content = bounds(&mut cx, "primary-body");
    let wordmark = bounds(&mut cx, "aster-wordmark");
    let logo = bounds(&mut cx, "aster-wordmark-logo");
    let motto = bounds(&mut cx, "aster-wordmark-motto");
    let card = bounds(&mut cx, "input-card");
    assert_eq!(logo.size, size(px(LOGO_W), px(LOGO_H)));
    assert_eq!(wordmark.size.height, px(WORDMARK_H));
    assert_eq!(logo.top(), wordmark.top());
    assert_eq!(motto.bottom(), wordmark.bottom());
    assert!(logo.bottom() < motto.top(), "标志应位于标语正上方");
    assert_eq!(logo.center().x, wordmark.center().x);
    assert_eq!(motto.center().x, wordmark.center().x);
    assert_eq!(
        content.bottom() - card.bottom(),
        px(16.),
        "Work 输入卡与托盘整体应距纸面底边 16px"
    );
    assert!(wordmark.bottom() < card.top());
    assert_eq!(wordmark.center().x, card.center().x);

    cx.simulate_resize(size(px(crate::ai_input::MIN_WINDOW_W), px(600.)));
    wait(&mut cx, 32);
    let small_content = bounds(&mut cx, "primary-body");
    let small_wordmark = bounds(&mut cx, "aster-wordmark");
    let small_card = bounds(&mut cx, "input-card");
    assert_eq!(
        small_content.bottom() - small_card.bottom(),
        px(crate::ai_input::WORK_CARD_BOTTOM_GAP)
    );
    assert!(small_wordmark.bottom() < small_card.top());
}
