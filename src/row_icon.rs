//! 图标的动效子系统:分层旋转 / 镜圈沿手柄轴翻转 + 一次性播放的状态。
//!
//! 从 `sidebar_panel.rs` 抽出来的两条理由:
//! - 它与「会话面板」这个概念零耦合——输入图标规格与播放状态,输出一个元素。
//!   将来别处要给图标加同款可点提示,搬过来就能用。
//! - 原先纯逻辑(动画包络与几何)与元素工厂挤在一个文件里,测试连 `use super::*` 都用不了,
//!   得手工挑符号导入以躲开 gpui 巨型泛型元素类型撑爆的宏展开递归限制。
//!
//! 13px 下的取舍全部记在各变体的注释里,动之前先读——每一条都是真机截图放大验过的。

use std::time::Duration;

use gpui::*;
use gpui_component::Icon;

use crate::assets::icons;
use crate::icon_asset::ICON_SIZE;

/// 镜圈只翻半圈,视觉上收窄再展开一次;播放与状态收尾共用时长。
const HANDLE_FLIP_MS: u64 = 400;

#[cfg(test)]
mod flip_tests;
#[cfg(test)]
mod lifecycle_tests;

/// 分层图标的动层或整枚图标的运动方式。
#[derive(Clone, Copy)]
pub enum Motion {
    /// 顺时针整圈:时钟指针,停在 360° 即回到原位。
    Spin,
}

impl Motion {
    /// 一次动效的时长(毫秒):渲染动画与熄灯定时器共用同一个值。
    const fn ms(self) -> u64 {
        match self {
            Self::Spin => 700,
        }
    }

    /// 进度 delta(0→1)处的变换。所有动效都以原位收尾,播完不留位移——
    /// 这是「让它自然播完」能无跳变的前提(见 [`play_once`])。
    fn at(self, delta: f32) -> Transformation {
        match self {
            // 整圈:360° 在画面上即原位
            Self::Spin => Transformation::rotate(percentage(delta)),
        }
    }
}

/// 熄灯定时器比动画多等的余量(毫秒):确保熄灯落在最后一帧之后,不切掉收尾定格。
///
/// 余量与播放时长在本模块合并计算,调用方只等待完整一轮,不额外拼接等待值。
const EXTINGUISH_MARGIN_MS: u64 = 20;

/// 一行图标当前的动效状态。
///
/// 与 [`RowIcon`](图标**规格**)分开:规格是编译期常量,状态每帧都在变。
/// 两者原先塞在同一个 enum 变体里,后果是每个构造点都要把状态元组拆成两个
/// 字段写进图标定义中间,四行入口重复了八处。
///
/// **两个字段不对外开放写**——宿主经 [`play_once`] 播放，纯转移只在模块内部使用。
/// 原先它们是 `pub`,调用方得记住「置 `playing` 的同时必须递增 `epoch`」:
/// 只置前者的话动画 id 不变,gpui 的 oneshot 播完即停,
/// 动效永不重放;而类型拦不住那种写法。
#[derive(Clone, Copy, Default)]
pub struct RowMotion {
    /// 播放中。悬停点起、定时器熄灭——理由见 [`Self::start`]。
    playing: bool,
    /// 动效纪元:进**动画 id** 驱动重放,兼作熄灯定时器的防串台票据。
    epoch: usize,
}

impl RowMotion {
    /// 悬停点火。返回**该等多久熄灯**;已在播放中则返回 `None`(不重放,
    /// 避免半程跳回起点的抽搐)。
    ///
    /// 返回的时长已含 [`EXTINGUISH_MARGIN_MS`] 余量,由 [`play_once`] 安排定时收尾;
    /// 余量与 [`RowIcon::hold_ms`] 同在本模块。
    ///
    /// **熄灯必须交给定时器,不能用 hover 的 false 边沿**,这是两个坑换来的:
    /// - 半程撤走鼠标,原先立刻切回静止分支,动层从当前位置瞬跳回原位;
    ///   改成让它自然播完(所有 [`Motion`] 都以原位收尾),收尾无跳变。
    /// - 面板收回时整行卸载,hover 的 false 边沿再也发不出来,状态会永久卡在
    ///   播放中,重开后首次悬停不动(得先移出行一次才恢复);定时器不依赖 hover 事件。
    fn start(&mut self, icon: RowIcon) -> Option<Duration> {
        if self.playing {
            return None;
        }
        self.playing = true;
        self.epoch += 1;
        Some(Duration::from_millis(icon.hold_ms() + EXTINGUISH_MARGIN_MS))
    }

    /// 熄灯。`epoch` 是起播时拿到的票据:不匹配说明期间又起过新一轮,本次作废
    /// (与 `reveal` 的过期释放票据同式)。返回是否真的熄了,
    /// 调用方据此决定要不要重绘。
    fn finish(&mut self, epoch: usize) -> bool {
        if !self.playing || self.epoch != epoch {
            return false;
        }
        self.playing = false;
        true
    }

    /// 当前纪元:起播后取来当熄灯定时器的票据。
    fn epoch(&self) -> usize {
        self.epoch
    }
}

/// 播放一轮并负责定时收尾。状态住在自己的 `Entity<RowMotion>` 里(栏图标按路径取
/// keyed state),起播与到期都访问这同一个实体。
///
/// 重入、减少动态效果、票据和通知只在这里处理。离开或卸载触发元素不截断动画，
/// 实体释放后则由弱句柄安静结束，等待中的任务不保活它。
pub(crate) fn play_once(host: &Entity<RowMotion>, icon: RowIcon, cx: &mut App) {
    if cx.reduce_motion() {
        return;
    }
    host.update(cx, |state, cx| {
        let Some(wait) = state.start(icon) else {
            return;
        };
        let ticket = state.epoch();
        cx.notify();
        cx.spawn(async move |this, cx| {
            // 保留原来的等待起点：任务获调度后等完整一轮，包含最后一帧的收尾余量。
            cx.background_executor().timer(wait).await;
            this.update(cx, |state, cx| {
                if state.finish(ticket) {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    });
}

/// 图标的动效形态,一律只在 hover 时发生。
#[derive(Clone, Copy)]
pub enum RowIcon {
    /// 两层叠放:still 层静止,moving 层悬停时做一次 motion 动效。
    ///
    /// 拆层是为了保住静止层直边的像素实度——13px 下运动中的直边会落半像素发虚,
    /// 时钟的圆环靠这个保住;动的只有指针那一层。
    Layered {
        still: &'static str,
        moving: &'static str,
        motion: Motion,
    },
    /// 手柄整根静止,镜圈绕手柄所在的对角轴立体翻转。拆层保住手柄的描边,
    /// 否则投影压缩到侧面时,手柄也会变细甚至消失。
    HandleFlip {
        handle: &'static str,
        lens: &'static str,
    },
}

impl RowIcon {
    /// 本形态一次动效的时长(毫秒)。各形态共用同一条熄灯路径,
    /// 所以时长也从同一个出口拿。
    pub fn hold_ms(self) -> u64 {
        match self {
            Self::Layered { motion, .. } => motion.ms(),
            Self::HandleFlip { .. } => HANDLE_FLIP_MS,
        }
    }
}

/// 渲染一枚入口行图标。`key` 是本行的稳定标识(不拿中文 label 当 id——改文案
/// 等于换掉元素身份,hover 态与动画进度会被连带重置),用作动画 id 前缀。
pub fn row_icon(key: &'static str, icon: RowIcon, state: RowMotion) -> AnyElement {
    // 图标盒与叠放层:各形态同一套骨架,盒子定尺寸、层各自吸满
    let icon_box = || {
        div()
            .relative()
            .w(px(ICON_SIZE))
            .h(px(ICON_SIZE))
            .flex_none()
    };
    let layer = || div().absolute().inset_0();
    // 尺寸从登记表取(装载时按同一个数吸附),盒子取默认的 ICON_SIZE:入口行图标都是默认尺寸
    let still_icon = |path: &'static str| Icon::empty().path(path).size(px(icons::box_px(path)));

    match icon {
        RowIcon::Layered {
            still,
            moving,
            motion,
        } => icon_box()
            // 静止层:永不参与动效,直边的像素实度不受影响
            .child(layer().child(still_icon(still)))
            .child(layer().child(moving_icon(key, moving, motion, state)))
            .into_any_element(),
        RowIcon::HandleFlip { handle, lens } => icon_box()
            .child(layer().child(flipping_lens(key, lens, state)))
            .child(layer().child(still_icon(handle)))
            .into_any_element(),
    }
}

/// 分层图标的动层;起播身份随 epoch 更新,保证离开再进入能重播。
fn moving_icon(
    key: &'static str,
    path: &'static str,
    motion: Motion,
    state: RowMotion,
) -> AnyElement {
    let icon = Icon::empty().path(path).size(px(icons::box_px(path)));
    if state.playing {
        // epoch 必须进动画元素自身的 id,挂内层 div 上不能让 oneshot 重放。
        icon.with_animation(
            (key, state.epoch),
            Animation::new(Duration::from_millis(motion.ms())).with_easing(ease_in_out),
            move |icon, delta| icon.transform(motion.at(delta)),
        )
        .into_any_element()
    } else {
        icon.into_any_element()
    }
}

/// 绕 y=x 轴翻半圈的正交投影:只经过一次侧面,避免整圈看起来连转两下。
/// 圆环关于手柄轴对称,180° 背面的轮廓与静态相同;轴上连接点全程固定。
fn handle_flip_matrix(delta: f32) -> TransformationMatrix {
    let projected = (delta.clamp(0., 1.) * std::f32::consts::PI).cos();
    let along = (1. + projected) / 2.;
    let across = (1. - projected) / 2.;
    TransformationMatrix {
        rotation_scale: [[along, across], [across, along]],
        translation: [0., 0.],
    }
}

fn flipping_lens(key: &'static str, path: &'static str, state: RowMotion) -> AnyElement {
    if !state.playing {
        return Icon::empty()
            .path(path)
            .size(px(icons::box_px(path)))
            .into_any_element();
    }
    div()
        .size_full()
        .with_animation(
            (key, state.epoch),
            Animation::new(Duration::from_millis(HANDLE_FLIP_MS)).with_easing(ease_in_out),
            move |frame, delta| {
                frame.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, cx| {
                            let center = bounds.center();
                            let scale = window.scale_factor();
                            // GPUI 的普通 Transformation 不能表达绕对角轴的投影;
                            // 这里仍走它的 SVG 资源、栅格缓存与继承色,只提供投影矩阵。
                            let transform = TransformationMatrix::unit()
                                .translate(center.scale(scale))
                                .compose(handle_flip_matrix(delta))
                                .translate(center.scale(-scale));
                            if let Err(error) = window.paint_svg(
                                bounds,
                                path.into(),
                                None,
                                transform,
                                window.text_style().color,
                                cx,
                            ) {
                                eprintln!("搜索镜圈绘制失败:{error}");
                            }
                        },
                    )
                    .size_full(),
                )
            },
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Motion, RowIcon, RowMotion, EXTINGUISH_MARGIN_MS, HANDLE_FLIP_MS};

    /// 熄灯定时器按 `hold_ms` 等动画播完,两者必须同源:短了会切掉收尾定格,
    /// 长了则动效播完还亮着。
    #[test]
    fn hold_matches_the_animation_length() {
        let motion = Motion::Spin;
        let icon = RowIcon::Layered {
            still: crate::assets::icons::CLOCK_DIAL,
            moving: crate::assets::icons::CLOCK_HANDS,
            motion,
        };
        assert_eq!(icon.hold_ms(), motion.ms());
    }

    #[test]
    fn search_waits_for_the_whole_motion_before_replaying() {
        let icon = RowIcon::HandleFlip {
            handle: crate::assets::icons::SEARCH_HANDLE,
            lens: crate::assets::icons::SEARCH_LENS,
        };
        assert_eq!(icon.hold_ms(), HANDLE_FLIP_MS);
        let mut state = RowMotion::default();
        let wait = state.start(icon).unwrap();
        assert_eq!(
            wait.as_millis(),
            u128::from(HANDLE_FLIP_MS + EXTINGUISH_MARGIN_MS)
        );
        let first = state.epoch();
        assert!(state.start(icon).is_none());
        assert!(state.finish(first));
        assert!(state.start(icon).is_some());
        assert!(state.epoch() > first);
    }

    // ── 动效状态的两个转移 ────────────────────────────────────────────────
    // 纯转移在本模块守住播放中不重放、起播递增 epoch 与过期票据作废。
    // 异步入口只负责完整等待和通知,这些状态规则不需要 gpui 环境就能测试。

    fn a_layered_icon() -> RowIcon {
        RowIcon::Layered {
            still: "icons/clock-dial.svg",
            moving: "icons/clock-hands.svg",
            motion: Motion::Spin,
        }
    }

    #[test]
    fn starting_advances_the_epoch_and_reports_how_long_to_wait() {
        let icon = a_layered_icon();
        let mut motion = RowMotion::default();
        assert_eq!(motion.epoch(), 0);

        let wait = motion.start(icon).expect("静止态应当能起播");
        assert_eq!(
            wait.as_millis() as u64,
            icon.hold_ms() + EXTINGUISH_MARGIN_MS,
            "等待时长应当已含熄灯余量,调用方不该再自己加"
        );
        assert_eq!(
            motion.epoch(),
            1,
            "起播必须递增 epoch,否则动画 id 不变、不重放"
        );
    }

    /// 播放中再次悬停直接返回:不重放,避免半程跳回起点的抽搐。
    /// 且**不能动 epoch**——动了就等于换了动画 id,gpui 会从头再播一遍。
    #[test]
    fn starting_again_mid_play_is_a_no_op() {
        let icon = a_layered_icon();
        let mut motion = RowMotion::default();
        motion.start(icon).unwrap();
        let epoch = motion.epoch();

        for _ in 0..3 {
            assert!(motion.start(icon).is_none(), "播放中不该重放");
        }
        assert_eq!(motion.epoch(), epoch, "播放中重复点火不该动 epoch");
    }

    #[test]
    fn finishing_with_the_right_ticket_puts_the_row_back_to_rest() {
        let icon = a_layered_icon();
        let mut motion = RowMotion::default();
        motion.start(icon).unwrap();
        let ticket = motion.epoch();

        assert!(motion.finish(ticket), "票据匹配应当熄灯");
        assert!(!motion.finish(ticket), "已熄的不该再熄一次(会白重绘一帧)");
        assert!(motion.start(icon).is_some(), "熄灯后应当能再次起播");
    }

    /// 期间又起过新一轮时,上一轮的定时器到点必须作废——否则它会把**新**这一轮
    /// 的动效提前掐掉,画面上是动到一半突然定住。
    #[test]
    fn a_stale_ticket_does_not_extinguish_a_newer_round() {
        let icon = a_layered_icon();
        let mut motion = RowMotion::default();
        motion.start(icon).unwrap();
        let stale = motion.epoch();

        // 第一轮熄灯后立刻又起一轮:此时上一轮的定时器仍在飞
        assert!(motion.finish(stale));
        motion.start(icon).unwrap();

        assert!(!motion.finish(stale), "过期票据不该掐掉新一轮");
        assert!(motion.finish(motion.epoch()), "新一轮的票据仍应有效");
    }

    /// 每一轮的 epoch 都不同 ⇒ 动画 id 随之更新 ⇒
    /// gpui 的 oneshot 会重放。同 `reveal.rs` 里那条。
    #[test]
    fn every_round_gets_a_fresh_epoch() {
        let icon = a_layered_icon();
        let mut motion = RowMotion::default();
        let mut seen = Vec::new();
        for _ in 0..4 {
            motion.start(icon).unwrap();
            seen.push(motion.epoch());
            assert!(motion.finish(motion.epoch()));
        }
        assert!(
            seen.windows(2).all(|w| w[1] > w[0]),
            "每轮 epoch 必须推进,否则动画 id 不变、不重放:{seen:?}"
        );
    }

    /// 熄灯余量必须为正:等于动画时长的话,熄灯可能落在最后一帧之前,
    /// 收尾定格被切掉——所有 Motion 都以原位收尾,切掉就看得见跳一下。
    #[test]
    fn the_extinguish_margin_outlasts_the_animation() {
        const { assert!(EXTINGUISH_MARGIN_MS > 0, "余量为 0 时熄灯可能切掉收尾帧") };
        let icon = a_layered_icon();
        let mut motion = RowMotion::default();
        let wait = motion.start(icon).unwrap().as_millis() as u64;
        assert!(wait > icon.hold_ms(), "等待时长必须严格长于动画时长");
    }
}
