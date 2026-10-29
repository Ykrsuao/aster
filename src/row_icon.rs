//! 图标的动效子系统:盒盖淡化 / 分层位移 / 镜圈沿手柄轴翻转 + 一次性播放的状态。
//!
//! 从 `sidebar_panel.rs` 抽出来的两条理由:
//! - 它与「会话面板」这个概念零耦合——输入图标规格与播放状态,输出一个元素。
//!   将来别处要给图标加同款可点提示,搬过来就能用。
//! - 原先纯逻辑(淡化映射)与元素工厂挤在一个文件里,测试连 `use super::*` 都用不了,
//!   得手工挑符号导入以躲开 gpui 巨型泛型元素类型撑爆的宏展开递归限制。
//!
//! 13px 下的取舍全部记在各变体的注释里,动之前先读——每一条都是真机截图放大验过的。

use std::time::Duration;

use gpui::*;
use gpui_component::Icon;

use crate::assets::icons;
use crate::icon_asset::ICON_SIZE;

/// 盒盖两端各用 120ms 交叉淡化,中间保持 220ms:轻抬的幅度虽小,仍留出看清的时间。
const LID_FADE_MS: u64 = 120;
const LID_HOLD_MS: u64 = 220;
/// 动画与熄灯定时器从分段节奏派生总长,避免保持期被全程 easing 拉长或压短。
const LID_MS: u64 = LID_FADE_MS * 2 + LID_HOLD_MS;
/// 保留 1px 轻抬幅度,整像素位移保住直边清晰。
const LID_LIFT_PX: f32 = 1.;
/// 「落笔」动效的位移峰值(像素):13px 图标上约 9%,看得见又不越出图标盒。
const DIP_PX: f32 = 1.2;
/// 扩展三角形只轻抬一个整像素,避免清晰的贴图在移动中被重新插值成灰边。
const LIFT_PX: f32 = 1.;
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
    /// 沿笔轴 45° 落下再抬回:square-pen 的笔,半波正弦,终点回原位。
    Dip,
    /// 垂直上浮再落回:扩展图标只移动上方三角形。
    Lift,
}

impl Motion {
    /// 一次动效的时长(毫秒):渲染动画与熄灯定时器共用同一个值。
    const fn ms(self) -> u64 {
        match self {
            Self::Spin => 700,
            Self::Dip => 380,
            Self::Lift => 460,
        }
    }

    /// 进度 delta(0→1)处的变换。所有动效都以原位收尾,播完不留位移——
    /// 这是「让它自然播完」能无跳变的前提(见 [`play_once`])。
    fn at(self, delta: f32) -> Transformation {
        match self {
            // 整圈:360° 在画面上即原位
            Self::Spin => Transformation::rotate(percentage(delta)),
            Self::Dip => {
                let t = half_wave(delta, DIP_PX);
                Transformation::translate(point(px(-t), px(t)))
            }
            Self::Lift => Transformation::translate(point(px(0.), px(-lift_offset(delta)))),
        }
    }
}

/// 半波正弦包络:0 → 峰值 → 0。两种位移动效共用同一条,「终点回原位」这条
/// 不变量因此只需在这里守住一次(见 `tests::half_wave_returns_to_rest`)。
///
/// 抽成独立函数也是为了能测:`Transformation` 的字段与 `into_matrix` 都是私有的,
/// 拿到变换值之后反而验不了——包络留在这一层才够得着。
fn half_wave(delta: f32, peak: f32) -> f32 {
    (delta * std::f32::consts::PI).sin() * peak
}

fn lift_offset(delta: f32) -> f32 {
    half_wave(delta, LIFT_PX).round()
}

/// 熄灯定时器比动画多等的余量(毫秒):确保熄灯落在最后一帧之后,不切掉收尾定格。
///
/// 这个值以前住在 `SidebarPanel::play_row_motion` 里(一句 `hold_ms + 20`),而
/// 它的理由却写在本文件的注释里——一个决定,两个文件,谁都不知道对方会不会改。
const EXTINGUISH_MARGIN_MS: u64 = 20;

/// 一行图标当前的动效状态。
///
/// 与 [`RowIcon`](图标**规格**)分开:规格是编译期常量,状态每帧都在变。
/// 两者原先塞在同一个 enum 变体里,后果是每个构造点都要把状态元组拆成两个
/// 字段写进图标定义中间,四行入口重复了八处。
///
/// **两个字段不对外开放写**——宿主经 [`play_once`] 播放，纯转移只在模块内部使用。
/// 原先它们是 `pub`,调用方得记住「置 `playing` 的同时必须递增 `epoch`」:
/// 只置前者的话 [`layer_anim_id`] 算出的 id 不变,gpui 的 oneshot 播完即停,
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

/// 播放一轮并负责定时收尾。两种宿主只提供稳定的状态位置：栏图标的状态本身，
/// 或会话面板里按入口索引固定的数组槽位；起播与到期都访问这个位置。
///
/// 重入、减少动态效果、票据和通知只在这里处理。离开或卸载触发元素不截断动画，
/// 宿主释放后则由弱句柄安静结束；访问闭包只捕获索引，不保活宿主。
pub(crate) fn play_once<T: 'static>(
    host: &mut T,
    icon: RowIcon,
    access: impl Fn(&mut T) -> &mut RowMotion + 'static,
    cx: &mut Context<T>,
) {
    if cx.reduce_motion() {
        return;
    }
    let state = access(host);
    let Some(wait) = state.start(icon) else {
        return;
    };
    let ticket = state.epoch();
    cx.notify();
    cx.spawn(async move |this, cx| {
        // 保留原来的等待起点：任务获调度后等完整一轮，包含最后一帧的收尾余量。
        cx.background_executor().timer(wait).await;
        this.update(cx, |host, cx| {
            if access(host).finish(ticket) {
                cx.notify();
            }
        })
        .ok();
    })
    .detach();
}

/// 图标的动效形态,一律只在 hover 时发生。
#[derive(Clone, Copy)]
pub enum RowIcon {
    /// 盒体常显,盒盖轻抬后合回:同一 lid 在原位与上方 1px 处交叉淡化。
    ///
    /// Lucide archive 可沿现有元素拆开,不用改原坐标。盖子全是轴向直边,不能像
    /// [`Self::Layered`] 那样连续平移——13px 下会落半像素发虚。两个姿态都固定在
    /// 整像素位置,只动画透明度;盒体与把手全程不动,合回后与静态图一致。
    /// 资源入口裁去箱体上端与闭合盖底重合的一行,留出开盖空隙而不增加抬升。
    Lid {
        still: &'static str,
        lid: &'static str,
    },
    /// 两层叠放:still 层静止,moving 层悬停时做一次 motion 动效。
    ///
    /// 拆层是为了保住静止层直边的像素实度——13px 下运动中的直边会落半像素发虚,
    /// 时钟的圆环、方框的四边都靠这个保住;动的只有斜线(指针 / 笔身),本就靠
    /// 抗锯齿成形,动起来不会更糊。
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
    /// 本形态一次动效的时长(毫秒)。盒盖包含抬起、保持与合回三段,
    /// 各形态共用同一条熄灯路径,所以时长也从同一个出口拿。
    pub fn hold_ms(self) -> u64 {
        match self {
            Self::Lid { .. } => LID_MS,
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
        RowIcon::Lid { still, lid } => {
            let root = icon_box().child(layer().child(still_icon(still)));
            if state.playing {
                // 同一盖子两处固定位置,原位层 1-op、抬起层 op。位移不随 delta 变化,
                // 所有直边始终落在吸附后的像素中心上。
                root.child(layer().child(lid_fade_layer(key, lid, state.epoch, false)))
                    .child(layer().child(
                        div().relative().top(px(-LID_LIFT_PX)).child(lid_fade_layer(
                            key,
                            lid,
                            state.epoch,
                            true,
                        )),
                    ))
                    .into_any_element()
            } else {
                root.child(layer().child(still_icon(lid)))
                    .into_any_element()
            }
        }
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

/// 盒盖两层的动画 id。两层必须互不相同、又各自随 epoch 重放,于是把层号折进
/// 整数位而不是拼字符串:`(&'static str, usize)` 这一路的 `ElementId` 走
/// `NamedInteger` + `SharedString::new_static`,**不分配**;而 `format!` 拼名字
/// 与 `(ElementId, &str)` 的 `NamedChild` 都要在动画的每一帧上堆分配一次。
fn layer_anim_id(key: &'static str, epoch: usize, raised: bool) -> (&'static str, usize) {
    (key, epoch * 2 + usize::from(raised))
}

/// 线性时间进度→抬起层不透明度。缓动分别落在两个 120ms 过渡内,
/// 中间 220ms 确实保持全开;若先对全程 easing,三个时段就不再是声明的时长。
fn lid_opacity(delta: f32) -> f32 {
    let fade = LID_FADE_MS as f32 / LID_MS as f32;
    if delta < fade {
        ease_in_out(delta / fade)
    } else if delta > 1. - fade {
        ease_in_out((1. - delta) / fade)
    } else {
        1.
    }
}

/// 盒盖的两个姿态共用时间映射,终点回到原位常显、抬起层全隐,熄灯时无跳变。
fn lid_fade_layer(
    key: &'static str,
    path: &'static str,
    epoch: usize,
    raised: bool,
) -> impl IntoElement {
    Icon::empty()
        .path(path)
        .size(px(icons::box_px(path)))
        .with_animation(
            layer_anim_id(key, epoch, raised),
            Animation::new(Duration::from_millis(LID_MS)).with_easing(linear),
            move |icon, delta| {
                let op = lid_opacity(delta);
                icon.opacity(if raised { op } else { 1. - op })
            },
        )
}

#[cfg(test)]
mod tests {
    use super::{
        half_wave, layer_anim_id, lid_opacity, lift_offset, Motion, RowIcon, RowMotion, DIP_PX,
        EXTINGUISH_MARGIN_MS, HANDLE_FLIP_MS, LID_FADE_MS, LID_HOLD_MS, LID_LIFT_PX, LID_MS,
        LIFT_PX,
    };

    /// 从实际资源入口取吸附后的图层,按 GPUI 的 2 倍栅格化量全开状态。
    /// 只检查位移是整数抓不到描边仍相接的问题;盖底和箱顶之间应完整空出一行。
    #[test]
    fn the_open_archive_lid_has_a_clean_pixel_gap_above_the_box() {
        use crate::assets::{icons, Assets};
        use gpui::AssetSource as _;
        use resvg::{tiny_skia, usvg};

        let size = icons::box_px(icons::ARCHIVE_BOX) as u32;
        assert_eq!(icons::box_px(icons::ARCHIVE_LID), size as f32);
        // 留出运动余量,避免越出图标盒的盖子被测试画布裁掉后误判为空白。
        let padding = LID_LIFT_PX.ceil() as u32 + 1;
        let height = size + padding * 2;
        let rasterize = |path, offset: f32| {
            let data = Assets.load(path).unwrap().unwrap();
            let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).unwrap();
            let scale = size as f32 * 2. / tree.size().width();
            let mut raster = tiny_skia::Pixmap::new(size * 2, height * 2).unwrap();
            resvg::render(
                &tree,
                tiny_skia::Transform::from_row(
                    scale,
                    0.,
                    0.,
                    scale,
                    0.,
                    (padding as f32 + offset) * 2.,
                ),
                &mut raster.as_mut(),
            );
            (0..height)
                .map(|y| {
                    (0..size)
                        .map(|x| {
                            let mut sum = 0.;
                            for dy in 0..2 {
                                for dx in 0..2 {
                                    sum += f32::from(
                                        raster.pixel(x * 2 + dx, y * 2 + dy).unwrap().alpha(),
                                    );
                                }
                            }
                            sum / (4. * 255.)
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        };
        let body = rasterize(icons::ARCHIVE_BOX, 0.);
        let closed = rasterize(icons::ARCHIVE_LID, 0.);
        let raised = rasterize(icons::ARCHIVE_LID, -LID_LIFT_PX);
        let original = rasterize("icons/archive.svg", 0.);
        // 裁去的只能是盖底已覆盖的箱体描边,闭合后的每一像素都应保留原版外观。
        for y in 0..height as usize {
            for x in 0..size as usize {
                let composed = closed[y][x] + body[y][x] * (1. - closed[y][x]);
                assert!(
                    (composed - original[y][x]).abs() < 0.02,
                    "闭合轮廓在 ({x},{y}) 改变:原版 {},拆层后 {composed}",
                    original[y][x],
                );
            }
        }
        let hold = (LID_FADE_MS + LID_HOLD_MS / 2) as f32 / LID_MS as f32;
        let opacity = lid_opacity(hold);
        let body_top = body
            .iter()
            .position(|row| row.iter().any(|&ink| ink > 0.02))
            .expect("箱体不能为空白");
        let lid_bottom = (0..height as usize)
            .rfind(|&y| {
                (0..size as usize).any(|x| {
                    let raised_ink = raised[y][x] * opacity;
                    let closed_ink = closed[y][x] * (1. - opacity);
                    raised_ink + closed_ink * (1. - raised_ink) > 0.02
                })
            })
            .expect("全开的盖子不能为空白");
        let gap = body_top as i32 - lid_bottom as i32 - 1;
        assert!(
            gap >= 1,
            "全开盖底在第 {} 行,箱顶在第 {} 行,仅有 {gap}px 留白;抬升为 {LID_LIFT_PX}px",
            lid_bottom as i32 - padding as i32,
            body_top as i32 - padding as i32,
        );
    }

    /// 淡化映射的数学性质:端点归零、保持期全开、任意时刻两层之和恒为 1
    /// (互补是「互不叠影」的前提——各取一半时重合描边只到 75% 有效浓度,
    /// 不会出现双线加粗)。
    #[test]
    fn lid_opacity_is_complementary_and_holds() {
        let fade = LID_FADE_MS as f32 / LID_MS as f32;
        // 端点与保持期
        assert_eq!(lid_opacity(0.), 0.);
        assert_eq!(lid_opacity(1.), 0.);
        assert_eq!(lid_opacity(0.5), 1.);
        // 两端的缓动在各自 120ms 中点恰好半透明。
        assert!((lid_opacity(fade / 2.) - 0.5).abs() < 1e-6);
        assert!((lid_opacity(1. - fade / 2.) - 0.5).abs() < 1e-6);
        // 全程互补且不越界
        for i in 0..=1000 {
            let d = i as f32 / 1000.;
            let op = lid_opacity(d);
            assert!((0.0..=1.0).contains(&op), "opacity out of range at {d}");
            assert!((op + (1. - op) - 1.).abs() < 1e-6);
        }
    }

    /// 淡出与淡入关于中点镜像对称:op(d) == op(1 - d),合回路径与掀开路径同形,
    /// 动画回到端点时恰好回到原样(熄灯换分支无跳变的前提)。
    #[test]
    fn lid_close_mirrors_open() {
        for i in 0..=1000 {
            let d = i as f32 / 1000.;
            let l = lid_opacity(d);
            let r = lid_opacity(1. - d);
            assert!((l - r).abs() < 1e-4, "asymmetry at {d}: {l} vs {r}");
        }
    }

    /// 开合只各占 120ms,保持必须完整覆盖中间 220ms;缓动只影响过渡内部。
    #[test]
    fn lid_timing_keeps_the_hold_between_two_eased_transitions() {
        let opacity_at = |ms: u64| lid_opacity(ms as f32 / LID_MS as f32);
        for ms in LID_FADE_MS..=LID_FADE_MS + LID_HOLD_MS {
            assert!((opacity_at(ms) - 1.).abs() < 1e-6, "{ms}ms 未保持全开");
        }
        assert!(opacity_at(LID_FADE_MS - 1) < 1.);
        assert!(opacity_at(LID_FADE_MS + LID_HOLD_MS + 1) < 1.);
        // 区分缓动与线性硬推:开头慢于线性,末段快于线性,回落与之镜像。
        assert!(opacity_at(LID_FADE_MS / 4) < 0.25);
        assert!(opacity_at(LID_FADE_MS * 3 / 4) > 0.75);
    }

    /// 整像素抬起保住直边,保留用户指定的轻抬幅度,盖顶不越出图标盒。
    #[test]
    fn the_lid_lift_preserves_pixel_alignment_and_stays_inside_the_box() {
        const {
            assert!(LID_LIFT_PX > 0.);
            assert!(1.5 - LID_LIFT_PX - crate::icon_asset::ICON_STROKE_PX / 2. >= 0.);
        }
        assert_eq!(LID_LIFT_PX.fract(), 0.);
        assert_eq!(LID_LIFT_PX, 1.);
    }

    /// 盒盖两层的动画 id 必须互不相同(否则两层共用一份进度,交叉淡化塌成单层),
    /// 且每层都随 epoch 变化(否则 oneshot 播完即停、永不重放)。
    #[test]
    fn lid_layers_get_distinct_ids_that_advance_with_the_epoch() {
        for epoch in 0..8 {
            let (out, into) = (
                layer_anim_id("row", epoch, true),
                layer_anim_id("row", epoch, false),
            );
            assert_ne!(out, into, "同一轮里两层撞了 id");
            assert_ne!(
                out,
                layer_anim_id("row", epoch + 1, true),
                "淡出层没随 epoch 走"
            );
            assert_ne!(
                into,
                layer_anim_id("row", epoch + 1, false),
                "淡入层没随 epoch 走"
            );
        }
    }

    /// 熄灯定时器按 `hold_ms` 等动画播完,两者必须同源:短了会切掉收尾定格,
    /// 长了则动效播完还亮着。
    #[test]
    fn hold_matches_the_animation_length() {
        assert_eq!(
            RowIcon::Lid {
                still: "a",
                lid: "b"
            }
            .hold_ms(),
            LID_MS
        );
        for motion in [Motion::Spin, Motion::Dip, Motion::Lift] {
            let icon = RowIcon::Layered {
                still: "a",
                moving: "b",
                motion,
            };
            assert_eq!(icon.hold_ms(), motion.ms());
        }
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

    /// 位移类动效的包络必须**以原位收尾**——「让它自然播完」能无跳变的全部前提。
    /// 收尾若不归零,鼠标半程撤走后动层会停在偏移处,熄灯瞬间跳回。
    ///
    /// Spin 不在此列:它收在 360°,画面上等同原位但结构上不等于起点,而 gpui 的
    /// `Transformation` 字段与 `into_matrix` 都是私有的,验不到。旋转本身只是一行
    /// 转发给 gpui 的 `percentage`,没有自己的算式要守。
    #[test]
    fn half_wave_returns_to_rest() {
        for peak in [DIP_PX, LIFT_PX] {
            assert!(half_wave(0., peak).abs() < 1e-5, "起点不在原位");
            assert!(half_wave(1., peak).abs() < 1e-5, "终点不在原位,熄灯会跳变");
            // 中点取满峰值:动效幅度确实等于常量声明的那个值
            assert!((half_wave(0.5, peak) - peak).abs() < 1e-5);
            // 全程单向不折返(不越过峰值、不反向),否则 13px 上会读成抖动。
            // 两端各留 1e-5 容差:sin(π) 的浮点结果是 -1.05e-7 而非正零。
            for i in 0..=1000 {
                let d = i as f32 / 1000.;
                let v = half_wave(d, peak);
                assert!((-1e-5..=peak + 1e-5).contains(&v), "包络越界于 {d}: {v}");
            }
        }
    }

    #[test]
    fn the_triangle_lift_never_crosses_fractional_pixels() {
        assert_eq!(lift_offset(0.), 0.);
        assert_eq!(lift_offset(1.), 0.);
        assert_eq!(lift_offset(0.5), LIFT_PX);
        for i in 0..=1000 {
            let offset = lift_offset(i as f32 / 1000.);
            assert_eq!(offset.fract(), 0., "三角形不能停在分数像素上");
            assert!((0.0..=LIFT_PX).contains(&offset));
        }
    }

    // ── 动效状态的两个转移 ────────────────────────────────────────────────
    // 这两条规则原先埋在 `SidebarPanel::play_row_motion` 里,和 `cx.spawn` 拌在
    // 一起,要 `Context` 才跑得起来——于是「已在播放中不重放」「起播必须递增
    // epoch」「票据防串台」这几条一条也测不了,而它们正是那个方法注释里记着的
    // 两个坑的直接来源。搬成纯转移后不需要任何 gpui 环境。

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

    /// 每一轮的 epoch 都不同 ⇒ [`layer_anim_id`] 每轮都给出新的动画 id ⇒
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
