use std::time::{Duration, Instant};

use gpui::Context;

pub const ANIMATION_DURATION: Duration = Duration::from_millis(150);
/// 收回动画播完后再落到隐藏态的延迟:比动画多 10ms,确保最后一帧不被切掉。
const HIDE_DELAY: Duration = Duration::from_millis(160);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RevealPhase {
    Hidden,
    Open,
    Closing,
}

/// 一次开合动画的渲染参数:进动画 id 的 epoch,加一条按进度求尺寸的插值。
/// 调用方不必知道当前是开还是合——展开与收回共用 [`Self::size_at`] 一条式子,
/// 渲染侧因此不再需要按阶段分两个分支各写一遍插值。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevealAnimation {
    phase: RevealPhase,
    /// 动画纪元:必须进 `with_animation` 的**动画 id**——gpui 按动画元素自身的
    /// id 存进度,oneshot 播完即停,id 不变就永不重放(挂在内层 div 的 id 上无效)。
    pub epoch: usize,
    from: f32,
}

impl RevealAnimation {
    /// 动画进度 `delta`(0→1)处的尺寸。展开朝 `open_size` 走、收回朝 0 走,
    /// 起点一律是反向续走时记下的当前屏上尺寸。
    pub fn size_at(&self, delta: f32, open_size: f32) -> f32 {
        lerp_size(self.phase, self.from, delta, open_size)
    }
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
}
