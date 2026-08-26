use std::time::{Duration, Instant};

use gpui::{
    ease_out_quint, px, Animation, AnimationElement, AnimationExt, Context, IntoElement, Pixels,
};

/// 开合动画时长。**私有**:渲染交接整个收在 [`RevealAnimation::animate`] 里,
/// 调用方不再需要拿到它——曾经它是 `pub` 的,唯一用途就是被两个调用点原样传回来,
/// 而 [`RevealState::size_now`] 又拿同一个值去推算反向续走的起点。传错一个就静默失步。
const ANIMATION_DURATION: Duration = Duration::from_millis(150);
/// 收回动画播完后再落到隐藏态的延迟:比动画多 10ms,确保最后一帧不被切掉。
/// 「必须大于 ANIMATION_DURATION」这条由 [`tests::the_hide_delay_outlasts_the_animation`] 钉住。
const HIDE_DELAY: Duration = Duration::from_millis(160);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RevealPhase {
    Hidden,
    Open,
    Closing,
}

/// 一次开合动画的渲染参数。调用方不必知道当前是开还是合——展开与收回共用
/// [`Self::size_at`] 一条式子,渲染侧因此不再需要按阶段分两个分支各写一遍插值。
///
/// 字段全私有:整个 gpui 交接由 [`Self::animate`] 完成,见那里的注释。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevealAnimation {
    phase: RevealPhase,
    epoch: usize,
    from: f32,
}

impl RevealAnimation {
    /// 把开合动画挂到 `element` 上。`key` 是本实例的动画 id 前缀(各实例必须互不
    /// 相同,否则 gpui 按 id 存的进度会串台);`apply` 只管把算好的尺寸落到哪一维。
    ///
    /// **这个方法存在的全部理由,是它替调用方做掉三件零强制、错了还没有任何信号的事:**
    /// - `epoch` 必须折进**动画 id**。gpui 按动画元素自身的 id 存进度,oneshot 播完
    ///   即停,id 不变就永不重放——漏了它,栏只能展开一次,之后再也不动。没有编译错、
    ///   没有测试红。(挂在内层 div 的 id 上同样无效。)
    /// - 动画时长必须与 [`RevealState::size_now`] 推算反向续走起点用的那个值是同一个。
    ///   传成别的,反向那一瞬的起点就与屏上那一帧对不上。
    /// - 缓动必须是 `ease_out_quint`,与 [`ease_out_quint_copy`] 逐点一致。以前这条
    ///   只写在注释里:把调用点换成别的缓动,全部测试照绿,而反向续走开始按一条渲染器
    ///   没在画的曲线算起点——正是这套机器存在就是为了防的那次闪跳。
    ///
    /// 同 `row_icon.rs::layer_anim_id` 的思路:易错的 id 拼装收进一个具名的地方,
    /// 顺带变得可测(见 [`tests::each_transition_advances_the_animation_epoch`])。
    pub fn animate<E>(
        self,
        element: E,
        key: &'static str,
        open_size: f32,
        apply: impl Fn(E, Pixels) -> E + 'static,
    ) -> AnimationElement<E>
    where
        E: IntoElement + 'static,
    {
        element.with_animation(
            anim_id(key, self.epoch),
            Animation::new(ANIMATION_DURATION).with_easing(ease_out_quint()),
            move |element, delta| apply(element, px(self.size_at(delta, open_size))),
        )
    }

    /// 动画进度 `delta`(0→1)处的尺寸。展开朝 `open_size` 走、收回朝 0 走,
    /// 起点一律是反向续走时记下的当前屏上尺寸。
    fn size_at(&self, delta: f32, open_size: f32) -> f32 {
        lerp_size(self.phase, self.from, delta, open_size)
    }
}

/// 开合动画的 id:实例 key + epoch。
///
/// 单独成函数是为了**能测**——`AnimationElement` 的 id 字段私有、没有访问器,
/// 交出去之后再验不了,只能钉住喂进去的这个值(同 `row_icon.rs::layer_anim_id`)。
/// 走 `(&'static str, usize)` 这一路的 `ElementId` 不分配;`format!` 拼名字会在
/// 动画的每一帧上堆分配一次。
fn anim_id(key: &'static str, epoch: usize) -> (&'static str, usize) {
    (key, epoch)
}

/// 从 `from` 朝 `phase` 对应的目标插值到进度 `delta` 处。展开与收回两个方向、
/// 渲染与反向续走的估算,全走这一条式子——插值只写一遍。
fn lerp_size(phase: RevealPhase, from: f32, delta: f32, open_size: f32) -> f32 {
    let target = if phase == RevealPhase::Open {
        open_size
    } else {
        0.
    };
    from + (target - from) * delta
}

/// gpui `ease_out_quint` 的手抄件:反向续走要推算「此刻屏上的实际尺寸」,
/// 而 gpui 只把缓动交给渲染管线,拿不到进度值,只能自己算一遍。
///
/// **两者必须逐点一致**——换一条式子推算就与画面对不上,反向那一瞬间即是一次闪跳。
/// 这条约束跨 crate,升级 gpui 时没有任何编译期信号,靠
/// [`tests::hand_copy_matches_gpui_ease_out_quint`] 钉住。
fn ease_out_quint_copy(t: f32) -> f32 {
    1. - (1. - t).powi(5)
}

/// 边栏与面板共用的开合状态机:统一处理反向续走、动画票据与延迟卸载。
pub struct RevealState {
    phase: RevealPhase,
    epoch: usize,
    animation_from: f32,
    animation_started: Instant,
}

impl RevealState {
    pub fn hidden() -> Self {
        Self::new(RevealPhase::Hidden)
    }

    pub fn open() -> Self {
        Self::new(RevealPhase::Open)
    }

    fn new(phase: RevealPhase) -> Self {
        Self {
            phase,
            epoch: 0,
            animation_from: 0.,
            animation_started: Instant::now(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.phase == RevealPhase::Open
    }

    pub fn animation(&self) -> Option<RevealAnimation> {
        (self.phase != RevealPhase::Hidden).then_some(RevealAnimation {
            phase: self.phase,
            epoch: self.epoch,
            from: self.animation_from,
        })
    }

    pub fn expand(&mut self, open_size: f32) -> bool {
        if self.is_open() {
            return false;
        }

        self.start_transition(RevealPhase::Open, open_size);
        true
    }

    pub fn collapse(&mut self, open_size: f32) -> Option<usize> {
        if !self.is_open() {
            return None;
        }

        self.start_transition(RevealPhase::Closing, open_size);
        Some(self.epoch)
    }

    pub fn finish_collapse(&mut self, epoch: usize) -> bool {
        if self.epoch != epoch || self.phase != RevealPhase::Closing {
            return false;
        }

        self.phase = RevealPhase::Hidden;
        true
    }

    fn start_transition(&mut self, phase: RevealPhase, open_size: f32) {
        self.animation_from = self.size_now(open_size);
        self.animation_started = Instant::now();
        self.phase = phase;
        self.epoch += 1;
    }

    fn size_now(&self, open_size: f32) -> f32 {
        let elapsed = self.animation_started.elapsed().as_secs_f32();
        let t = (elapsed / ANIMATION_DURATION.as_secs_f32()).min(1.);
        lerp_size(
            self.phase,
            self.animation_from,
            ease_out_quint_copy(t),
            open_size,
        )
    }
}

/// 持有一个 [`RevealState`] 的视图。实现它即可复用 [`collapse_and_unmount`],
/// 不必各自抄一遍 spawn 定时器。
pub trait HasReveal: 'static {
    fn reveal(&mut self) -> &mut RevealState;
}

/// 收回并安排延迟卸载:先起收回动画,[`HIDE_DELAY`] 后把状态落到隐藏(该视图
/// 从此完全不渲染)。epoch 当票据带进定时器——期间若又展开过,到点时票据不匹配
/// 即作废(见 [`RevealState::finish_collapse`]),不会把新展开的视图卸掉。
pub fn collapse_and_unmount<T: HasReveal>(view: &mut T, open_size: f32, cx: &mut Context<T>) {
    let Some(epoch) = view.reveal().collapse(open_size) else {
        return;
    };
    cx.notify();
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(HIDE_DELAY).await;
        this.update(cx, |view, cx| {
            if view.reveal().finish_collapse(epoch) {
                cx.notify();
            }
        })
        .ok();
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 反向续走的估算式必须与渲染用的 gpui `ease_out_quint` 逐点一致,否则
    /// 「从当前屏上尺寸续走」算出来的起点与画面上那一帧对不上,反向即闪跳。
    /// 这条约束跨 crate,升级 gpui 时没有编译期信号——只有这里会红。
    #[test]
    fn hand_copy_matches_gpui_ease_out_quint() {
        let gpui_easing = gpui::ease_out_quint();
        for i in 0..=100 {
            let t = i as f32 / 100.;
            let (ours, theirs) = (ease_out_quint_copy(t), gpui_easing(t));
            assert!(
                (ours - theirs).abs() < 1e-6,
                "缓动式与 gpui 漂移:t={t} 手抄={ours} gpui={theirs}"
            );
        }
    }

    #[test]
    fn collapse_only_finishes_for_the_active_epoch() {
        let mut reveal = RevealState::open();
        let closing_epoch = reveal.collapse(31.).unwrap();

        assert!(reveal.expand(31.));
        assert!(!reveal.finish_collapse(closing_epoch));
        assert_eq!(reveal.animation().unwrap().phase, RevealPhase::Open);
    }

    #[test]
    fn hidden_reveal_ignores_collapse() {
        let mut reveal = RevealState::hidden();

        assert_eq!(reveal.collapse(31.), None);
        assert!(reveal.animation().is_none());
    }

    /// 渲染侧的插值:展开朝 open_size 走、收回朝 0 走,起点一律是 `from`。
    /// 两个方向共用一条式子,是「渲染不再按阶段分两个分支」的前提。
    #[test]
    fn size_at_interpolates_both_directions_from_the_same_origin() {
        let opening = RevealAnimation {
            phase: RevealPhase::Open,
            epoch: 1,
            from: 0.,
        };
        assert_eq!(opening.size_at(0., 31.), 0.);
        assert_eq!(opening.size_at(1., 31.), 31.);

        let closing = RevealAnimation {
            phase: RevealPhase::Closing,
            epoch: 2,
            from: 31.,
        };
        assert_eq!(closing.size_at(0., 31.), 31.);
        assert_eq!(closing.size_at(1., 31.), 0.);
    }

    /// 中途反向:展开到一半被收回时,从**当前屏上尺寸**收到 0,不跳回全开重放。
    /// 这是 `from` 存在的全部理由——端点重放就是肉眼可见的闪跳。
    #[test]
    fn size_at_resumes_from_current_size_when_reversed_midway() {
        let reversed = RevealAnimation {
            phase: RevealPhase::Closing,
            epoch: 3,
            from: 12.,
        };
        assert_eq!(reversed.size_at(0., 31.), 12.);
        assert_eq!(reversed.size_at(0.5, 31.), 6.);
        assert_eq!(reversed.size_at(1., 31.), 0.);
    }

    /// `animate` 把 epoch 折进动画 id,所以「每次开合都换一个 id」这条等价于
    /// 「每次转场 epoch 都推进」。漏了它 gpui 的 oneshot 播完即停,栏只能展开一次。
    ///
    /// 同 `row_icon.rs` 的 `swap_layers_get_distinct_ids_that_advance_with_the_epoch`:
    /// 拿不到元素内部,就钉住喂进 id 的那个数。
    #[test]
    fn each_transition_advances_the_animation_epoch() {
        let mut reveal = RevealState::hidden();
        let mut seen = Vec::new();
        // 交替开合若干轮,收集每次转场后的 epoch
        for _ in 0..4 {
            assert!(reveal.expand(31.));
            seen.push(reveal.animation().unwrap().epoch);
            assert!(reveal.collapse(31.).is_some());
            seen.push(reveal.animation().unwrap().epoch);
        }
        // 严格递增 ⇒ 两两不同 ⇒ 动画 id 每次都是新的
        assert!(
            seen.windows(2).all(|w| w[1] > w[0]),
            "epoch 必须每次转场都推进,否则动画 id 不变、oneshot 不重放:{seen:?}"
        );
    }

    /// 已展开时重复 `expand` 必须是空操作,**且不推进 epoch**:边缘手势会在触发区里
    /// 每个 mouse-move 都调一次 expand,推进 epoch 就等于每帧重放一次展开动画。
    #[test]
    fn expanding_while_already_open_changes_nothing() {
        let mut reveal = RevealState::hidden();
        assert!(reveal.expand(31.));
        let settled = reveal.animation().unwrap();

        for _ in 0..5 {
            assert!(!reveal.expand(31.), "已展开时 expand 应报「没变」");
        }
        assert_eq!(
            reveal.animation().unwrap(),
            settled,
            "重复 expand 不该动 epoch,否则展开动画每帧重放"
        );
    }

    /// 收回的正常收尾:票据对得上就落到隐藏态,视图从此完全不渲染。
    /// 原先只测了票据不匹配那一路,没有任何测试说明「卸载真的会发生」。
    #[test]
    fn a_matching_ticket_unmounts_the_view() {
        let mut reveal = RevealState::open();
        let epoch = reveal.collapse(31.).unwrap();

        // 收回动画进行中仍要渲染(否则最后一帧被切掉)
        assert!(reveal.animation().is_some());
        assert!(reveal.finish_collapse(epoch));
        assert!(
            reveal.animation().is_none(),
            "票据匹配的收尾应落到隐藏态,视图不再渲染"
        );
        // 到点后再来一次不该重复生效
        assert!(!reveal.finish_collapse(epoch));
    }

    /// 延迟卸载必须晚于动画收尾,否则视图在最后一帧之前就被摘掉,收回看着像被截断。
    /// 同 `row_icon.rs::hold_matches_the_animation_length` 那条耦合,只是方向相反:
    /// 那边要求相等,这边要求严格更久。
    #[test]
    fn the_hide_delay_outlasts_the_animation() {
        assert!(
            HIDE_DELAY > ANIMATION_DURATION,
            "卸载延迟 {HIDE_DELAY:?} 必须晚于动画时长 {ANIMATION_DURATION:?},否则收回被截断"
        );
    }

    /// 动画 id 必须同时带上实例 key 与 epoch。
    ///
    /// 少了 epoch:同一个 id 上 gpui 的 oneshot 播完即停,栏只能展开一次。
    /// 少了 key:三条垫片共用一个 id,动画进度互相串台。
    /// 这两条以前只写在注释里,`animate` 交出元素之后就再没有验证的机会。
    #[test]
    fn the_animation_id_carries_both_the_key_and_the_epoch() {
        assert_ne!(
            anim_id("spacer", 1),
            anim_id("spacer", 2),
            "换 epoch 必须换 id,否则 oneshot 不重放"
        );
        assert_ne!(
            anim_id("left-spacer", 1),
            anim_id("top-spacer", 1),
            "换实例必须换 id,否则三条垫片的动画进度串台"
        );
    }
}
