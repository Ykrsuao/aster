//! 入口行图标的动效子系统:两种形态(换枚 / 分层位移)+ 一次性播放的状态。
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

use crate::chrome::ICON_SIZE;

/// 换枚式动效(folder 开盖)的总时长(毫秒):淡入 + 保持全开 + 淡出。
/// 取 Spin 同值,三行的节奏落在同一档。
const SWAP_MS: u64 = 700;
/// 换枚式动效两端淡入/淡出的时长(毫秒)。硬切没有中间帧,13px 下像闪屏;
/// 90ms 足够读出过渡又不拖节奏,剩下的时长全部留给「开盖」本身。
const SWAP_FADE_MS: u64 = 90;
/// 「落笔」动效的位移峰值(像素):13px 图标上约 9%,看得见又不越出图标盒。
const DIP_PX: f32 = 1.2;
/// 拓展三角形上浮峰值:只动斜边层,保住方块直边与圆环的像素实度。
const LIFT_PX: f32 = 1.4;

/// 分层图标里动层的运动方式。
#[derive(Clone, Copy)]
pub enum Motion {
    /// 顺时针整圈:时钟指针,停在 360° 即回到原位。
    Spin,
    /// 沿笔轴 45° 落下再抬回:square-pen 的笔,半波正弦,终点回原位。
    Dip,
    /// 垂直上浮再落回:拓展图标只移动上方三角形。
    Lift,
}

impl Motion {
    /// 一次动效的时长(毫秒):渲染动画与熄灯定时器共用同一个值。
    fn ms(self) -> u64 {
        match self {
            Self::Spin => 700,
            Self::Dip => 380,
            Self::Lift => 460,
        }
    }

    /// 进度 delta(0→1)处的变换。三种动效都以原位收尾,播完不留位移——
    /// 这是「让它自然播完」能无跳变的前提(见 `SidebarPanel::play_row_motion`)。
    fn at(self, delta: f32) -> Transformation {
        match self {
            // 整圈:360° 在画面上即原位
            Self::Spin => Transformation::rotate(percentage(delta)),
            Self::Dip => {
                let t = half_wave(delta, DIP_PX);
                Transformation::translate(point(px(-t), px(t)))
            }
            Self::Lift => Transformation::translate(point(px(0.), px(-half_wave(delta, LIFT_PX)))),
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

/// 一行图标当前的动效状态。
///
/// 与 [`RowIcon`](图标**规格**)分开:规格是编译期常量,状态每帧都在变。
/// 两者原先塞在同一个 enum 变体里,后果是每个构造点都要把状态元组拆成两个
/// 字段写进图标定义中间,四行入口重复了八处。
#[derive(Clone, Copy, Default)]
pub struct RowMotion {
    /// 播放中。悬停点起、定时器熄灭——不在鼠标离开时熄,理由见
    /// `SidebarPanel::play_row_motion`。
    pub playing: bool,
    /// 动效纪元:进**动画 id** 驱动重放,兼作熄灯定时器的防串台票据。
    pub epoch: usize,
}

/// 入口行图标的两种形态,一律只在 hover 时发生(见 `panel_entry_row`)。
#[derive(Clone, Copy)]
pub enum RowIcon {
    /// 悬停时换另一枚(folder → folder-open 的开盖),保持 [`SWAP_MS`] 后自动换回。
    ///
    /// 闭合的 folder 拆不出动层——唯一的非轴对齐段是折角那一小截斜线,动它会把轮廓
    /// 撕开,所以这一行做不成 [`Self::Layered`] 的位移动效,改走换枚。两枚同为 Lucide
    /// 24 网格、描边 1.4(2026-08-16 自 1.5 下调:folder 等效线宽实测同排最粗,大实底
    /// 轮廓 + 长直边落整像素行,1.5 视觉超重;依据记在 folder.svg 头注释);换枚靠透明度
    /// 交叉淡化出中间帧,全程不带 transform,直边不会在动效中途被劈进两列。
    /// 节奏与 Layered 一致:同样是 hover 点火、定时器熄灯、回落原样。
    Swap {
        idle: &'static str,
        hover: &'static str,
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
}

impl RowIcon {
    /// 本形态一次动效的时长(毫秒)。位移动效取动画时长,换枚取开盖的保持时长,
    /// 两者共用同一条熄灯路径,所以时长也从同一个出口拿。
    pub fn hold_ms(self) -> u64 {
        match self {
            Self::Swap { .. } => SWAP_MS,
            Self::Layered { motion, .. } => motion.ms(),
        }
    }
}

/// 渲染一枚入口行图标。`key` 是本行的稳定标识(不拿中文 label 当 id——改文案
/// 等于换掉元素身份,hover 态与动画进度会被连带重置),用作动画 id 前缀。
pub fn row_icon(key: &'static str, icon: RowIcon, state: RowMotion) -> AnyElement {
    // 图标盒与叠放层:两种形态同一套骨架,盒子定尺寸、层各自吸满
    let icon_box = || {
        div()
            .relative()
            .w(px(ICON_SIZE))
            .h(px(ICON_SIZE))
            .flex_none()
    };
    let layer = || div().absolute().inset_0();
    let still_icon = |path: &'static str| Icon::empty().path(path).size(px(ICON_SIZE));

    match icon {
        RowIcon::Swap { idle, hover } => {
            // 两枚叠放、对向同步交叉淡化(静止层 1→0 的同时悬停层 0→1):
            // 只淡一枚、另一枚常显会把两副轮廓叠在一起,看起来加粗加黑;
            // 保持期静止层完全不可见,悬停层独占。全程不动像素、直边不落
            // 半像素——换枚硬切在 13px 上像闪屏,交叉淡化是这行唯一能出
            // 中间帧又不糊像素的走法(具体淡法见 swap_fade_layer)。
            let root = icon_box().child(layer().child(if state.playing {
                swap_fade_layer(key, idle, state.epoch, true).into_any_element()
            } else {
                still_icon(idle).into_any_element()
            }));
            // 悬停层只在播放时入树;熄灯时静止层回到常显、画面无跳变
            // (与 Layered「动画以原位收尾」同式)。
            if state.playing {
                root.child(layer().child(swap_fade_layer(key, hover, state.epoch, false)))
                    .into_any_element()
            } else {
                root.into_any_element()
            }
        }
        RowIcon::Layered {
            still,
            moving,
            motion,
        } => {
            let moving_icon = Icon::empty().path(moving).size(px(ICON_SIZE));
            // 动层:悬停时播一次 motion。epoch 必须进**动画 id**——gpui 按动画元素
            // 自身 id 存进度,oneshot 播完即停,id 不变就永不重放(挂内层 div id 上无效)
            let moving_layer = if state.playing {
                layer()
                    .child(moving_icon.with_animation(
                        (key, state.epoch),
                        Animation::new(Duration::from_millis(motion.ms())).with_easing(ease_in_out),
                        move |icon, delta| icon.transform(motion.at(delta)),
                    ))
                    .into_any_element()
            } else {
                layer().child(moving_icon).into_any_element()
            };
            icon_box()
                // 静止层:永不参与动效,直边的像素实度不受影响
                .child(layer().child(still_icon(still)))
                .child(moving_layer)
                .into_any_element()
        }
    }
}

/// 换枚两层的动画 id。两层必须互不相同、又各自随 epoch 重放,于是把层号折进
/// 整数位而不是拼字符串:`(&'static str, usize)` 这一路的 `ElementId` 走
/// `NamedInteger` + `SharedString::new_static`,**不分配**;而 `format!` 拼名字
/// 与 `(ElementId, &str)` 的 `NamedChild` 都要在动画的每一帧上堆分配一次。
fn layer_anim_id(key: &'static str, epoch: usize, fade_out: bool) -> (&'static str, usize) {
    (key, epoch * 2 + usize::from(fade_out))
}

/// 换枚淡化的进度→不透明度映射:淡入(0→1)、保持全开、淡出(1→0)。
/// 总时长 = SWAP_MS,与熄灯定时器同拍(定时器晚 20ms,见 play_row_motion);
/// 静止层取 1-op、悬停层取 op,两枚对向同步,互不叠影。
fn swap_fade_opacity(delta: f32, fade: f32) -> f32 {
    if delta < fade {
        delta / fade
    } else if delta > 1. - fade {
        (1. - delta) / fade
    } else {
        1.
    }
}

/// 换枚淡化的一层:path 图标按 `fade_out` 方向随 SWAP_MS 动画走,
/// 与另一层对向同步(fade_out 层取 1-op、fade_in 层取 op),互不叠影。
/// 动画以「本层回到原位」收尾,熄灯换分支时画面无跳变。
fn swap_fade_layer(
    key: &'static str,
    path: &'static str,
    epoch: usize,
    fade_out: bool,
) -> impl IntoElement {
    let fade = SWAP_FADE_MS as f32 / SWAP_MS as f32;
    Icon::empty()
        .path(path)
        .size(px(ICON_SIZE))
        .with_animation(
            layer_anim_id(key, epoch, fade_out),
            Animation::new(Duration::from_millis(SWAP_MS)).with_easing(ease_in_out),
            move |icon, delta| {
                let op = swap_fade_opacity(delta, fade);
                icon.opacity(if fade_out { 1. - op } else { op })
            },
        )
}

#[cfg(test)]
mod tests {
    use super::{
        half_wave, layer_anim_id, swap_fade_opacity, Motion, RowIcon, DIP_PX, LIFT_PX,
        SWAP_FADE_MS, SWAP_MS,
    };

    /// 淡化映射的数学性质:端点归零、保持期全开、任意时刻两层之和恒为 1
    /// (互补是「互不叠影」的前提——各取一半时重合描边只到 75% 有效浓度,
    /// 不会出现双线加粗)。
    #[test]
    fn swap_fade_opacity_is_complementary_and_holds() {
        let fade = SWAP_FADE_MS as f32 / SWAP_MS as f32;
        // 端点与保持期
        assert_eq!(swap_fade_opacity(0., fade), 0.);
        assert_eq!(swap_fade_opacity(1., fade), 0.);
        assert_eq!(swap_fade_opacity(0.5, fade), 1.);
        // 淡入中段线性:delta = fade/2 时恰好半透明
        assert!((swap_fade_opacity(fade / 2., fade) - 0.5).abs() < 1e-6);
        // 淡出中段线性:delta = 1 - fade/2 时恰好半透明
        assert!((swap_fade_opacity(1. - fade / 2., fade) - 0.5).abs() < 1e-6);
        // 全程互补且不越界
        for i in 0..=1000 {
            let d = i as f32 / 1000.;
            let op = swap_fade_opacity(d, fade);
            assert!((0.0..=1.0).contains(&op), "opacity out of range at {d}");
            assert!((op + (1. - op) - 1.).abs() < 1e-6);
        }
    }

    /// 淡出与淡入关于中点镜像对称:op(d) == op(1 - d),合回路径与掀开路径同形,
    /// 动画回到端点时恰好回到原样(熄灯换分支无跳变的前提)。
    #[test]
    fn swap_fade_out_mirrors_fade_in() {
        let fade = SWAP_FADE_MS as f32 / SWAP_MS as f32;
        for i in 0..=1000 {
            let d = i as f32 / 1000.;
            let l = swap_fade_opacity(d, fade);
            let r = swap_fade_opacity(1. - d, fade);
            assert!((l - r).abs() < 1e-4, "asymmetry at {d}: {l} vs {r}");
        }
    }

    /// 换枚两层的动画 id 必须互不相同(否则两层共用一份进度,交叉淡化塌成单层),
    /// 且每层都随 epoch 变化(否则 oneshot 播完即停、永不重放)。
    #[test]
    fn swap_layers_get_distinct_ids_that_advance_with_the_epoch() {
        for epoch in 0..8 {
            let (out, into) = (
                layer_anim_id("row", epoch, true),
                layer_anim_id("row", epoch, false),
            );
            assert_ne!(out, into, "同一轮里两层撞了 id");
            assert_ne!(out, layer_anim_id("row", epoch + 1, true), "淡出层没随 epoch 走");
            assert_ne!(into, layer_anim_id("row", epoch + 1, false), "淡入层没随 epoch 走");
        }
    }

    /// 熄灯定时器按 `hold_ms` 等动画播完,两者必须同源:短了会切掉收尾定格,
    /// 长了则动效播完还亮着。
    #[test]
    fn hold_matches_the_animation_length() {
        assert_eq!(
            RowIcon::Swap {
                idle: "a",
                hover: "b"
            }
            .hold_ms(),
            SWAP_MS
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
}
