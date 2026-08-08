use std::time::{Duration, Instant};

pub const ANIMATION_DURATION: Duration = Duration::from_millis(150);
pub const HIDE_DELAY: Duration = Duration::from_millis(160);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RevealPhase {
    Hidden,
    Open,
    Closing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevealAnimation {
    pub phase: RevealPhase,
    pub epoch: usize,
    pub from: f32,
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
        let target = if self.is_open() { open_size } else { 0. };
        let elapsed = self.animation_started.elapsed().as_secs_f32();
        let t = (elapsed / ANIMATION_DURATION.as_secs_f32()).min(1.);
        let eased = 1. - (1. - t).powi(5);
        self.animation_from + (target - self.animation_from) * eased
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
