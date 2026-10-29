//! 右面板在主内容内的布局:开合与全屏时面板和主内容共用同一条边,输入卡不被挤动。
//! 尺寸规则在 `right_panel/layout.rs` 与 `space_budget.rs` 测。

use super::*;

#[gpui::test]
fn right_panel_is_inside_main_content(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let content = bounds(&mut cx, "content");
    let panel = bounds(&mut cx, "right-panel");
    assert!(panel.origin.x >= content.origin.x);
    assert_eq!(
        panel.origin.x + panel.size.width,
        content.origin.x + content.size.width,
        "the right panel must end at the main content's right edge"
    );
    assert_eq!(panel.origin.y, content.origin.y);
    assert_eq!(panel.size.height, content.size.height);
}

#[gpui::test]
fn right_panel_resize_handle_covers_the_divider(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let panel = bounds(&mut cx, "right-panel");
    let handle = bounds(&mut cx, "right-panel-resize-handle");
    assert_eq!(handle.origin, panel.origin);
    assert_eq!(handle.size.width, px(8.));
    assert_eq!(handle.size.height, panel.size.height);
}

#[gpui::test]
fn right_panel_toggle_preserves_main_content_bounds(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    let content = bounds(&mut cx, "content");
    for (index, panel_open) in [true, false, true].into_iter().enumerate() {
        if index > 0 {
            toggle_right_panel(&app, &mut cx);
        }
        assert_eq!(bounds(&mut cx, "content"), content);
        let body = bounds(&mut cx, "primary-body");
        assert_eq!(
            (body.top(), body.bottom()),
            (content.top(), content.bottom()),
            "标题栏应放在主区内部，不能从正文的完整高度中另扣一行"
        );
        if panel_open {
            let title = bounds(&mut cx, "content-title-bar");
            let tabs = bounds(&mut cx, "right-panel-tab-bar");
            assert_eq!(title.top(), body.top());
            assert_eq!(title.left(), body.left());
            assert_eq!(title.right(), body.right());
            assert!(title.bottom() <= body.bottom());
            assert_eq!(
                (title.top(), title.bottom()),
                (tabs.top(), tabs.bottom()),
                "主区内部标题栏应与右面板标签栏齐高"
            );
        } else {
            assert!(cx.debug_bounds("content-title-bar").is_none());
        }
    }
}

/// 逐帧观察两个真实布局区域的接缝，能抓到面板与让位各自计时或误用目标宽度。
#[gpui::test]
fn right_panel_and_primary_content_share_the_same_edge_throughout_motion(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));

    for opening in [false, true] {
        let mut previous_width = if opening {
            0.
        } else {
            f32::from(bounds(&mut cx, "right-panel").size.width)
        };
        toggle_right_panel(&app, &mut cx);
        for _ in 0..3 {
            wait(&mut cx, 100);
            let primary = bounds(&mut cx, "primary-body");
            let panel = bounds(&mut cx, "right-panel");
            assert!(
                f32::from(primary.right() - panel.left()).abs() < 0.01,
                "主内容与面板必须在同一位置交接: primary={primary:?}, panel={panel:?}"
            );
            let width = f32::from(panel.size.width);
            assert!(
                if opening {
                    width > previous_width
                } else {
                    width < previous_width
                },
                "普通动画必须逐帧前进: opening={opening}, before={previous_width}, now={width}"
            );
            previous_width = width;
        }
        wait(&mut cx, 120);
    }
}

#[gpui::test]
fn right_panel_toggle_keeps_agent_content_at_the_same_vertical_position(cx: &mut TestAppContext) {
    let (app, mut visual) = app_with_right_panel(cx);
    // 直接使用面板开关，避免为点击底栏而先展开底边垫片，混入另一种高度变化。
    toggle_right_panel(&app, &mut visual);
    for _ in 0..3 {
        visual.run_until_parked();
        visual.update(|window, cx| window.draw(cx).clear(cx));
    }
    let content = bounds(&mut visual, "content");
    let card = bounds(&mut visual, "input-card");
    assert!(visual.debug_bounds("empty-chat-title").is_none());
    let bottom_open = visual.read(|cx| {
        app.read(cx).spacers[Edge::Bottom.index()]
            .read(cx)
            .is_target_open()
    });

    for panel_open in [true, false] {
        toggle_right_panel(&app, &mut visual);
        visual.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(bounds(&mut visual, "content"), content);
        visual.read(|cx| {
            assert_eq!(
                app.read(cx).right_panel.read(cx).is_target_open(),
                panel_open
            );
            assert_eq!(
                app.read(cx).spacers[Edge::Bottom.index()]
                    .read(cx)
                    .is_target_open(),
                bottom_open,
                "只比较右面板开合，底边垫片必须保持原状态"
            );
        });
        let current_card = bounds(&mut visual, "input-card");
        assert_eq!(
            (current_card.top(), current_card.bottom()),
            (card.top(), card.bottom()),
            "输入卡不能被标题栏挤动：panel_open={panel_open}"
        );
        assert_eq!(
            visual.debug_bounds("empty-chat-title").is_some(),
            panel_open,
            "「聊天」标题只随展开的右面板出现"
        );
    }
}

/// **拖到最宽之后再进全屏,面板不许先缩回去**(2026-09-18 用户报的:进全屏时面板看着
/// 「先向右走了然后再向左」)。
///
/// 根因:端点重定采样「现在画面多宽」时用的是**动画自己的端点**(`animation_target`),
/// 而**拖拽是绕过动画直接改 `resize.width()` 的**——那个端点还停在开合时的 360,于是重定
/// 从 360 起跳:面板宽度先跳回 360(左缘猛向右缩),再铺满。
///
/// 卡片是这条的探针:让位块取的就是 `current_size`,起点错了它会先被推右。**只看结束态是
/// 看不出来的**——`fullscreen_never_moves_the_input_card` 从默认宽度 360 起步,那个端点恰好
/// 是对的,所以放过去了。
#[gpui::test]
fn entering_fullscreen_after_a_drag_does_not_shrink_the_panel_first(cx: &mut TestAppContext) {
    let (_app, mut cx) = app_with_right_panel(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    settle(&mut cx);

    // 拖到普通上限——这一步之后「动画端点」与真实宽度就脱钩了。
    let content = bounds(&mut cx, "content");
    let limit = agent_right_limit(f32::from(content.size.width));
    let initial = f32::from(bounds(&mut cx, "right-panel").size.width);
    drag_right_panel(&mut cx, limit - initial + 500.);
    settle(&mut cx);
    assert_eq!(bounds(&mut cx, "right-panel").size.width, px(limit));
    let resting = bounds(&mut cx, "input-card");

    click_control(&mut cx, "right-panel-fullscreen");
    let card = bounds(&mut cx, "input-card");
    assert!(
        card.origin.x <= resting.origin.x + px(1.),
        "进全屏那一帧卡片被推右了(面板先缩回去了):{} → {}",
        resting.origin.x,
        card.origin.x
    );
    settle(&mut cx);
    assert_eq!(bounds(&mut cx, "right-panel"), bounds(&mut cx, "content"));
}

/// **从最宽的面板进全屏**:面板必须正好等于主内容,卡片不许把它挤开。
///
/// 与 `fullscreen_never_moves_the_input_card` 的区别是**起点**:那条从默认宽度 360 进全屏,
/// 这条先把面板拖到普通上限(主内容的 60%)——那时「普通宽度」离「满屏宽度」最近,让位块与
/// 端点重定最容易算错(2026-09-18 用户报的正是这条路径:「拉大最大宽度然后点全屏,输入卡
/// 把面板往右挤」)。两种主内容宽度都跑:会话面板开着(1320)与收起(整窗),后者的上限被
/// 顶到 `MAX_WIDTH` 900。
#[gpui::test]
fn entering_fullscreen_from_the_widest_panel_fills_the_whole_content(cx: &mut TestAppContext) {
    for close_sidebar in [false, true] {
        let (app, mut cx) = app_with_right_panel(cx);
        if close_sidebar {
            app.update(&mut cx, |app, cx| {
                app.sidebar_panel.update(cx, |panel, cx| panel.toggle(cx));
            });
            settle(&mut cx);
        }

        // 拖到普通上限;拖过头也只钉在那里。
        let content = bounds(&mut cx, "content");
        let limit = agent_right_limit(f32::from(content.size.width));
        let initial = f32::from(bounds(&mut cx, "right-panel").size.width);
        drag_right_panel(&mut cx, limit - initial + 500.);
        settle(&mut cx);
        assert_eq!(
            bounds(&mut cx, "right-panel").size.width,
            px(limit),
            "收起会话面板={close_sidebar}:先要钉在普通上限上"
        );

        // 进全屏。
        click_control(&mut cx, "right-panel-fullscreen");
        let content = bounds(&mut cx, "content");
        let panel = bounds(&mut cx, "right-panel");
        assert_eq!(
            panel, content,
            "收起会话面板={close_sidebar}:全屏面板必须正好等于主内容——\
             左缘留缝就是「卡片把面板往右挤」"
        );
        let card = bounds(&mut cx, "input-card");
        assert!(
            card.origin.x >= content.origin.x
                && card.origin.x + card.size.width <= content.origin.x + content.size.width,
            "收起会话面板={close_sidebar}:卡片跑到主内容外了:card={card:?} content={content:?}"
        );
        settle(&mut cx);
    }
}

/// **进出全屏不许动输入卡**(2026-09-18 用户报的两次:退出时卡片被挤出主内容区、
/// 进全屏时卡片向右跳)。
///
/// 这条测试必须让动画**真的按时间走**,所以有三个不显然的讲究:
/// - **关闭 `reduce_motion`**:减少动态效果会立即兑现终态，观察不到过渡中途。
/// - **通过 `wait` / `settle` 送帧**:只推进虚拟时钟不会触发平台帧回调，
///   必须用与生产相同的帧通知驱动布局。
/// - **用 Escape 退出,并在退出后立刻量**:Escape 是退出全屏的另一条正式入口,也绕开了
///   「再点一次按钮」——面板按钮的提示向下弹、优先级更高,鼠标已经停在按钮上时那一下
///   点击会落在提示上。退出后立即量起点，随后送帧检查收回途中。
///
/// 守的是**卡片的位置与是否落在主内容区内**,不是「让位块多宽」——面板怎么让位是实现细节。
#[gpui::test]
fn fullscreen_never_moves_the_input_card(cx: &mut TestAppContext) {
    let (_app, mut cx) = app_with_right_panel(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));

    let inside = |card: Bounds<Pixels>, content: Bounds<Pixels>| {
        card.origin.x >= content.origin.x
            && card.origin.x + card.size.width <= content.origin.x + content.size.width
    };
    let card_inside_content = |cx: &mut VisualTestContext, when: &str| {
        let content = bounds(cx, "content");
        let card = bounds(cx, "input-card");
        assert!(card.size.width > px(0.), "{when}:卡片被挤成 0 宽了");
        assert!(
            inside(card, content),
            "{when}:卡片跑出主内容区了:card={card:?} content={content:?}"
        );
        card.origin.x
    };

    // 让此刻在飞的动画(开合、左垫片)全部落地,面板才是稳定的普通态宽度。
    settle(&mut cx);
    let resting = card_inside_content(&mut cx, "普通态");

    // **进全屏**:面板从右往左盖上来。卡片下面要被盖住,但它自己**不该挪窝**——
    // 全屏多出来的那部分盖在内容上、不占行。只让 `settle` 在最后跑,所以下面这条
    // 量的就是过渡途中那一帧(用户看到「向右移动」的正是它)。
    click_control(&mut cx, "right-panel-fullscreen");
    let entering = card_inside_content(&mut cx, "进全屏的途中");
    assert!(
        entering <= resting + px(1.),
        "进全屏不许把卡片往右推:普通态在 {resting:?},进全屏途中跑到 {entering:?}"
    );

    settle(&mut cx);
    assert_eq!(
        bounds(&mut cx, "right-panel"),
        bounds(&mut cx, "content"),
        "面板应当已经停在满屏宽度上,否则退出这一段没被测到"
    );
    assert_eq!(
        card_inside_content(&mut cx, "全屏态"),
        resting,
        "全屏态卡片要停在原处(被面板盖住),不跟着面板挪"
    );

    // **退出全屏**:面板从满屏宽度往回收,收回途中它仍远大于普通宽度。
    cx.simulate_keystrokes("escape");
    let content = bounds(&mut cx, "content");
    let panel = bounds(&mut cx, "right-panel");
    assert!(
        panel.size.width > content.size.width * 0.9,
        "Escape 退出也必须从满屏宽度开始收(实测面板 {:?},主内容 {:?})——\
         一帧跳回普通宽度就是「退出没有动画」",
        panel.size.width,
        content.size.width
    );
    assert_eq!(
        card_inside_content(&mut cx, "退出全屏的途中"),
        resting,
        "退出全屏也不许动卡片:它就地被揭开,既不外戳也不右移"
    );
    settle(&mut cx);
    assert_eq!(card_inside_content(&mut cx, "退出并停稳后"), resting);
}

#[gpui::test]
fn right_panel_fullscreen_only_fills_main_content(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    click_control(&mut cx, "right-panel-fullscreen");
    let content = bounds(&mut cx, "content");
    assert!(content.origin.x > px(0.), "the left panel remains outside");
    assert_eq!(bounds(&mut cx, "right-panel"), content);

    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.sidebar_panel.update(cx, |panel, cx| panel.toggle(cx));
        });
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    // 父区域在 prepaint 中测量,右面板接到新尺寸后在下一帧重新布局。
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let wider_content = bounds(&mut cx, "content");
    assert!(wider_content.size.width > content.size.width);
    assert_eq!(bounds(&mut cx, "right-panel"), wider_content);
}

#[gpui::test]
fn the_same_panel_button_enters_and_exits_fullscreen(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let panel = bounds(&mut cx, "right-panel");
    let button = bounds(&mut cx, "right-panel-fullscreen");

    click_control(&mut cx, "right-panel-fullscreen");
    assert_eq!(bounds(&mut cx, "right-panel"), bounds(&mut cx, "content"));
    assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);

    click_control(&mut cx, "right-panel-fullscreen");
    assert_eq!(bounds(&mut cx, "right-panel"), panel);
    assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);
}
