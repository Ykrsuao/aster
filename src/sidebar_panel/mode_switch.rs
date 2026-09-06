use super::PanelEntry;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mode {
    Work,
    Code,
}

impl Mode {
    fn slider_pos(self) -> f32 {
        match self {
            Self::Work => 0.,
            Self::Code => 1.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ModeView {
    pub(super) current: Mode,
    pub(super) selected: Option<PanelEntry>,
    slider_from: f32,
    epoch: usize,
}

impl ModeView {
    pub(super) fn animation_id(self) -> (&'static str, usize) {
        ("mode-switcher-slide", self.epoch)
    }

    pub(super) fn slider_position(self, progress: f32) -> f32 {
        self.slider_from + (self.current.slider_pos() - self.slider_from) * progress
    }
}

pub(super) struct ModeSwitch {
    view: ModeView,
}

impl ModeSwitch {
    pub(super) fn new() -> Self {
        Self {
            view: ModeView {
                current: Mode::Work,
                selected: Some(PanelEntry::NewTask),
                slider_from: 0.,
                epoch: 0,
            },
        }
    }

    pub(super) fn view(&self) -> ModeView {
        self.view
    }

    pub(super) fn set_mode(&mut self, mode: Mode) -> bool {
        if self.view.current == mode {
            return false;
        }

        self.view.slider_from = self.view.current.slider_pos();
        self.view.current = mode;
        self.view.epoch += 1;
        if self
            .view
            .selected
            .is_some_and(|entry| !entry.visible_in(mode))
        {
            self.view.selected = Some(PanelEntry::NewTask);
        }
        true
    }

    pub(super) fn select_entry(&mut self, selected: Option<PanelEntry>) -> bool {
        if self.view.selected == selected {
            return false;
        }

        self.view.selected = selected;
        true
    }

    pub(super) fn on_panel_expand(&mut self) {
        self.view.slider_from = self.view.current.slider_pos();
    }
}

#[cfg(test)]
mod tests {
    use super::{Mode, ModeSwitch, PanelEntry};

    #[test]
    fn starts_in_work_with_new_task_and_a_settled_slider() {
        let view = ModeSwitch::new().view();
        assert_eq!(view.current, Mode::Work);
        assert_eq!(view.selected, Some(PanelEntry::NewTask));
        assert_eq!(view.animation_id(), ("mode-switcher-slide", 0));
        for progress in [0., 0.25, 0.5, 1.] {
            assert_eq!(view.slider_position(progress), 0.);
        }
    }

    #[test]
    fn switching_updates_mode_selection_and_animation_together() {
        let mut mode_switch = ModeSwitch::new();
        assert!(mode_switch.select_entry(Some(PanelEntry::Project)));
        assert!(mode_switch.set_mode(Mode::Code));

        let view = mode_switch.view();
        assert_eq!(view.current, Mode::Code);
        assert_eq!(view.selected, Some(PanelEntry::NewTask));
        assert_eq!(view.animation_id(), ("mode-switcher-slide", 1));
        assert_eq!(view.slider_position(0.), 0.);
        assert_eq!(view.slider_position(0.25), 0.25);
        assert_eq!(view.slider_position(1.), 1.);
    }

    #[test]
    fn selecting_the_current_mode_is_a_complete_no_op() {
        let mut mode_switch = ModeSwitch::new();
        for mode in [Mode::Work, Mode::Code, Mode::Work] {
            mode_switch.set_mode(mode);
            let moving = mode_switch.view();
            assert!(!mode_switch.set_mode(mode));
            assert_eq!(mode_switch.view(), moving);

            mode_switch.on_panel_expand();
            let settled = mode_switch.view();
            assert!(!mode_switch.set_mode(mode));
            assert_eq!(mode_switch.view(), settled);
        }
    }

    #[test]
    fn successive_switches_start_at_the_previous_mode_and_advance_animation_identity() {
        let mut mode_switch = ModeSwitch::new();
        for (mode, from, to) in [
            (Mode::Code, 0., 1.),
            (Mode::Work, 1., 0.),
            (Mode::Code, 0., 1.),
            (Mode::Work, 1., 0.),
        ] {
            let previous = mode_switch.view();
            assert!(mode_switch.set_mode(mode));
            let view = mode_switch.view();
            assert_eq!(view.current, mode);
            assert_eq!(view.animation_id().1, previous.animation_id().1 + 1);
            assert_eq!(view.slider_position(0.), from);
            assert_eq!(view.slider_position(0.5), 0.5);
            assert_eq!(view.slider_position(1.), to);
        }
    }

    #[test]
    fn selection_falls_back_when_the_row_leaves_the_new_mode() {
        for entry in [PanelEntry::Project, PanelEntry::Schedule] {
            let mut mode_switch = ModeSwitch::new();
            mode_switch.select_entry(Some(entry));
            mode_switch.set_mode(Mode::Code);
            assert_eq!(mode_switch.view().selected, Some(PanelEntry::NewTask));
        }
    }

    #[test]
    fn selection_survives_when_the_row_exists_in_both_modes() {
        for entry in [PanelEntry::NewTask, PanelEntry::Extensions] {
            let mut mode_switch = ModeSwitch::new();
            mode_switch.select_entry(Some(entry));
            for mode in [Mode::Code, Mode::Work] {
                mode_switch.set_mode(mode);
                assert_eq!(mode_switch.view().selected, Some(entry));
            }
        }
    }

    #[test]
    fn falling_back_is_not_undone_by_switching_back() {
        for entry in [PanelEntry::Project, PanelEntry::Schedule] {
            let mut mode_switch = ModeSwitch::new();
            mode_switch.select_entry(Some(entry));
            mode_switch.set_mode(Mode::Code);
            mode_switch.set_mode(Mode::Work);
            assert_eq!(mode_switch.view().selected, Some(PanelEntry::NewTask));
        }
    }

    #[test]
    fn no_selection_stays_empty() {
        let mut mode_switch = ModeSwitch::new();
        mode_switch.select_entry(None);
        for mode in [Mode::Code, Mode::Work] {
            mode_switch.set_mode(mode);
            assert_eq!(mode_switch.view().selected, None);
        }
    }

    #[test]
    fn selecting_an_entry_preserves_the_slider_animation() {
        let mut mode_switch = ModeSwitch::new();
        for mode in [Mode::Code, Mode::Work] {
            mode_switch.set_mode(mode);
            for selected in [
                Some(PanelEntry::Extensions),
                None,
                Some(PanelEntry::NewTask),
            ] {
                let before = mode_switch.view();
                assert!(mode_switch.select_entry(selected));
                let after = mode_switch.view();
                assert_eq!(after.selected, selected);
                assert_eq!(after.current, before.current);
                assert_eq!(after.animation_id(), before.animation_id());
                for progress in [0., 0.25, 1.] {
                    assert_eq!(
                        after.slider_position(progress),
                        before.slider_position(progress)
                    );
                }
            }
        }
    }

    #[test]
    fn selecting_the_current_entry_is_a_complete_no_op() {
        let mut mode_switch = ModeSwitch::new();
        mode_switch.set_mode(Mode::Code);
        for selected in [
            Some(PanelEntry::NewTask),
            Some(PanelEntry::Extensions),
            None,
        ] {
            mode_switch.select_entry(selected);
            let before = mode_switch.view();
            assert!(!mode_switch.select_entry(selected));
            assert_eq!(mode_switch.view(), before);
        }
    }

    #[test]
    fn reopening_settles_the_slider_without_resetting_selection_or_animation_identity() {
        let mut mode_switch = ModeSwitch::new();
        for (mode, position) in [(Mode::Code, 1.), (Mode::Work, 0.)] {
            mode_switch.set_mode(mode);
            for selected in [
                Some(PanelEntry::Extensions),
                None,
                Some(PanelEntry::NewTask),
            ] {
                mode_switch.select_entry(selected);
                let before = mode_switch.view();
                mode_switch.on_panel_expand();
                let after = mode_switch.view();
                assert_eq!(after.current, before.current);
                assert_eq!(after.selected, before.selected);
                assert_eq!(after.animation_id(), before.animation_id());
                for progress in [0., 0.25, 0.5, 1.] {
                    assert_eq!(after.slider_position(progress), position);
                }
                mode_switch.on_panel_expand();
                assert_eq!(mode_switch.view(), after);
            }
        }
    }

    #[test]
    fn switching_after_reopening_starts_a_new_animation() {
        let mut mode_switch = ModeSwitch::new();
        for (mode, from, to) in [(Mode::Code, 0., 1.), (Mode::Work, 1., 0.)] {
            mode_switch.on_panel_expand();
            let before = mode_switch.view();
            assert!(mode_switch.set_mode(mode));
            let after = mode_switch.view();
            assert_ne!(after.animation_id(), before.animation_id());
            assert_eq!(after.slider_position(0.), from);
            assert_eq!(after.slider_position(1.), to);
        }
    }
}
