//! 输入卡的尺寸:宽度上限、竖向节奏与用户点名的总高,以及字标与卡片的净距。

use super::*;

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
        CARD_BOTTOM_PAD, CARD_ICON_ROW_H, CARD_LINE_H, CARD_TEXT_SLACK, CARD_TOP_PAD, TRAY_BOTTOM_H,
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
        + TRAY_BOTTOM_H;
    assert_eq!(
        card.size.height,
        px(expected),
        "卡高与竖向节奏对不上——某一段改了但没同步进这条加法(实测 {} ,加法 {})",
        f32::from(card.size.height),
        expected
    );
    // 托盘包住整个卡面,目录选择入口直接占用底部留出的空间。
    let tray = bounds(&mut cx, "project-tray");
    let surface = bounds(&mut cx, "input-card-surface");
    let picker = bounds(&mut cx, "project-picker");
    let hit = bounds(&mut cx, "project-tray-hit");
    let folder = bounds(&mut cx, "project-tray-icon");
    let attachment = bounds(&mut cx, crate::assets::icons::PLUS_ATTACHMENT);
    assert_eq!(tray, card);
    assert_eq!(surface.origin, tray.origin);
    assert_eq!(surface.size.width, tray.size.width);
    assert!(picker.left() >= tray.left());
    assert!(picker.right() <= tray.right());
    assert_eq!(picker.top(), surface.bottom());
    assert_eq!(picker.bottom(), tray.bottom());
    assert_eq!(picker.size.height, px(TRAY_BOTTOM_H));
    assert_eq!(tray.size.height, surface.size.height + picker.size.height);
    assert_eq!(hit.center().y, picker.center().y);
    assert!(hit.top() > picker.top());
    assert!(hit.bottom() < picker.bottom());
    assert_eq!(
        folder.center().x,
        attachment.center().x,
        "文件夹与附件图标应当上下共用同一条中心线"
    );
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

/// 长文件夹名在托盘里中段打点,点击组与文字都不越过托盘两侧的内衬。
///
/// 点击组曾用外边距让出衬距再叠 `max_w_full`:百分比上限不扣外边距,长名字把组推出
/// 托盘右缘一个衬距,文字压过描边、点击区伸到托盘外。
#[gpui::test]
fn a_long_folder_name_stays_inside_the_tray(cx: &mut TestAppContext) {
    let folder = std::env::temp_dir().join(format!(
        "ruohe-tray-{}-{}",
        std::process::id(),
        "很长的工作文件夹名称".repeat(12)
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let project = cx.new(|_| Project::new());
    let (_app, mut cx) = app_with_project(cx, project.clone());
    project.update(&mut cx, |project, cx| project.restore(folder.clone(), cx));
    settle(&mut cx);
    let tray = bounds(&mut cx, "project-tray");
    let hit = bounds(&mut cx, "project-tray-hit");
    let icon = bounds(&mut cx, "project-tray-icon");
    let text = bounds(&mut cx, "project-tray-text");
    let attachment = bounds(&mut cx, crate::assets::icons::PLUS_ATTACHMENT);
    std::fs::remove_dir(&folder).ok();
    let pad = hit.left() - tray.left();
    let inset = px(crate::ai_input::TRAY_HIT_HORIZONTAL_PAD);
    assert!(pad > px(0.));
    assert_eq!(
        icon.center().x,
        attachment.center().x,
        "长名称不应挤偏文件夹与附件图标的共同中心线"
    );
    assert_eq!(icon.left(), hit.left() + inset);
    assert!(
        hit.right() <= tray.right() - pad,
        "点击组越过托盘右侧内衬:组右缘 {:?},托盘右缘 {:?}",
        hit.right(),
        tray.right()
    );
    assert!(text.right() <= hit.right() - inset);
}

/// 字标与输入卡保持 60px 净距、两者中线对齐;标志按共同画布比例绘制。
/// 标语宽度随系统字体而变,这里不量。
#[gpui::test]
fn the_wordmark_keeps_its_size_and_clearance_above_the_input_card(cx: &mut TestAppContext) {
    use crate::wordmark::LOGO_H;
    let (_app, mut cx) = open_app(cx);
    settle(&mut cx);
    let wordmark = bounds(&mut cx, "ruohe-wordmark");
    let logo = bounds(&mut cx, "ruohe-wordmark-logo");
    let card = bounds(&mut cx, "input-card");
    assert_eq!(logo.size, size(px(crate::logo::width(LOGO_H)), px(LOGO_H)));
    assert_eq!(wordmark.size.height, px(LOGO_H));
    assert_eq!(card.top() - wordmark.bottom(), px(60.));
    assert_eq!(wordmark.center().x, card.center().x);
}
