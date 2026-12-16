//! 通过与面板相同的模式操作和展示入口测真实帧，不人工兑现起点或收尾。
//! App 测试另外覆盖实际切页、按钮开合与拖拽接线；这里隔离其它动画以检查停帧。

use std::{cell::Cell, rc::Rc, time::Duration};

use futures::{FutureExt as _, StreamExt as _};
use gpui::{
    div, px, size, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window,
};

use super::{Mode, ModeSwitch, ModeView, PanelEntry};

struct Host {
    mode_switch: Entity<ModeSwitch>,
    shown: bool,
    output: Rc<Cell<Option<ModeView>>>,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self
            .mode_switch
            .update(cx, |state, cx| state.present(self.shown, window, cx));
        self.output.set(Some(view));
        div()
            .size_full()
            .flex()
            .items_start()
            .children(self.shown.then(|| {
                div()
                    .debug_selector(|| "mode-slider".into())
                    .ml(px(view.slider_position * 100.))
                    .size(px(20.))
            }))
    }
}

struct Mounted {
    host: Entity<Host>,
    mode_switch: Entity<ModeSwitch>,
    visual: VisualTestContext,
    output: Rc<Cell<Option<ModeView>>>,
}

impl Mounted {
    fn new(cx: &mut TestAppContext) -> Self {
        cx.update(|cx| cx.set_reduce_motion(false));
        let mode_switch = cx.new(|_| ModeSwitch::new());
        let output = Rc::new(Cell::new(None));
        let window = cx.open_window(size(px(240.), px(80.)), {
            let mode_switch = mode_switch.clone();
            let output = output.clone();
            move |_, _| Host {
                mode_switch,
                shown: true,
                output,
            }
        });
        let host = window.root(cx).unwrap();
        cx.run_until_parked();
        Self {
            host,
            mode_switch,
            visual: VisualTestContext::from_window(window.into(), cx),
            output,
        }
    }

    fn view(&self) -> ModeView {
        self.output.get().expect("必须已经经过真实 render")
    }

    fn selected(&self) -> Option<PanelEntry> {
        self.mode_switch
            .read_with(&self.visual, |state, _| state.selected())
    }

    fn set_mode(&mut self, mode: Mode) {
        self.mode_switch
            .update(&mut self.visual, |state, cx| state.set_mode(mode, cx));
    }

    fn select(&mut self, selected: Option<PanelEntry>) {
        self.mode_switch.update(&mut self.visual, |state, cx| {
            state.select_entry(selected, cx);
        });
    }

    fn show(&mut self, shown: bool) {
        self.host.update(&mut self.visual, |host, cx| {
            host.shown = shown;
            cx.notify();
        });
    }

    fn reduce_motion(&mut self, reduce: bool) {
        self.visual.update(|_, cx| cx.set_reduce_motion(reduce));
    }

    fn frame(&mut self) -> usize {
        self.visual
            .update(|window, cx| window.simulate_next_frame(cx))
    }

    fn advance(&mut self, milliseconds: u64) {
        self.visual
            .dispatcher
            .scheduler()
            .clock()
            .advance(Duration::from_millis(milliseconds));
        self.frame();
        self.visual.run_until_parked();
    }

    fn assert_position(&mut self, expected: f32) {
        assert!(
            (self.view().slider_position - expected).abs() < 1e-6,
            "展示位置 {} 应为 {expected}",
            self.view().slider_position
        );
        let rendered = self.visual.debug_bounds("mode-slider").unwrap().origin.x;
        assert!(
            (f32::from(rendered) - expected * 100.).abs() <= 0.5,
            "真实布局位置 {rendered:?} 未跟随展示位置 {expected}"
        );
    }

    fn assert_no_more_frames(&mut self) {
        // 允许设置变化前已经排好的一帧兑现，但不能续排。
        self.frame();
        assert_eq!(self.frame(), 0, "静止或隐藏时不能继续请求滑块动画帧");
    }
}

#[gpui::test]
fn starts_in_work_without_scheduling_slider_frames(cx: &mut TestAppContext) {
    let mut app = Mounted::new(cx);
    assert_eq!(app.view().current, Mode::Work);
    assert_eq!(app.selected(), Some(PanelEntry::NewChat));
    app.assert_position(0.);
    assert_eq!(app.frame(), 0);
}

#[gpui::test]
fn mode_and_selection_change_together_in_the_presented_view(cx: &mut TestAppContext) {
    let mut app = Mounted::new(cx);
    app.reduce_motion(true);
    app.assert_no_more_frames();
    let mut notifications = app.visual.notifications(&app.mode_switch);
    let mut host_notifications = app.visual.notifications(&app.host);
    // 没有动画续帧或宿主通知兜底，状态自身的通知必须足以更新真实展示。
    for selected in [Some(PanelEntry::Projects), None, Some(PanelEntry::NewChat)] {
        app.select(selected);
        assert_eq!(notifications.next().now_or_never(), Some(Some(())));
        assert_eq!(notifications.next().now_or_never(), None);
        assert_eq!(host_notifications.next().now_or_never(), None);
        assert_eq!(app.selected(), selected);
        for (mode, position) in [(Mode::Code, 1.), (Mode::Work, 0.)] {
            app.set_mode(mode);
            assert_eq!(notifications.next().now_or_never(), Some(Some(())));
            assert_eq!(notifications.next().now_or_never(), None);
            assert_eq!(host_notifications.next().now_or_never(), None);
            assert_eq!(app.view().current, mode);
            assert_eq!(app.selected(), selected, "入口和空选中必须保留");
            app.assert_position(position);
            app.assert_no_more_frames();
        }
    }
}

#[gpui::test]
fn the_slider_uses_200ms_and_stops_at_its_endpoint(cx: &mut TestAppContext) {
    let mut app = Mounted::new(cx);
    app.set_mode(Mode::Code);
    app.assert_position(0.);
    app.advance(50);
    app.assert_position(1. - 0.75_f32.powi(5));
    app.advance(50);
    app.assert_position(1. - 0.5_f32.powi(5));
    app.advance(100);
    app.assert_position(1.);
    assert_eq!(app.frame(), 0, "200ms 终点后不再安排下一帧");
}

#[gpui::test]
fn reselecting_the_current_mode_or_entry_does_not_restart_or_notify(cx: &mut TestAppContext) {
    let mut app = Mounted::new(cx);
    let mut notifications = app.visual.notifications(&app.mode_switch);
    let initial = app.view();
    app.set_mode(Mode::Work);
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(app.view(), initial);
    app.set_mode(Mode::Code);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(notifications.next().now_or_never(), None);
    app.advance(50);
    let before = app.view();
    app.set_mode(Mode::Code);
    assert_eq!(notifications.next().now_or_never(), None);
    app.select(Some(PanelEntry::NewChat));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(app.view(), before);

    app.select(Some(PanelEntry::Projects));
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(app.selected(), Some(PanelEntry::Projects));
    assert_eq!(
        app.view().slider_position,
        before.slider_position,
        "选中入口不能重播滑块"
    );
    app.select(Some(PanelEntry::Projects));
    assert_eq!(notifications.next().now_or_never(), None);
    app.advance(50);
    app.assert_position(1. - 0.5_f32.powi(5));
    app.advance(100);
    let settled = app.view();
    app.set_mode(Mode::Code);
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(app.view(), settled);
    app.assert_no_more_frames();
}

#[gpui::test]
fn successive_switches_start_from_the_previous_mode_endpoint(cx: &mut TestAppContext) {
    let mut app = Mounted::new(cx);
    for (mode, from, halfway) in [
        (Mode::Code, 0., 1. - 0.75_f32.powi(5)),
        (Mode::Work, 1., 0.75_f32.powi(5)),
        (Mode::Code, 0., 1. - 0.75_f32.powi(5)),
    ] {
        app.set_mode(mode);
        app.assert_position(from);
        app.advance(50);
        app.assert_position(halfway);
    }
}

#[gpui::test]
fn reshowing_settles_the_slider_and_preserves_mode_and_selection(cx: &mut TestAppContext) {
    for elapsed in [50, 250] {
        let mut app = Mounted::new(cx);
        app.set_mode(Mode::Code);
        app.select(Some(PanelEntry::Projects));
        app.advance(elapsed);
        app.show(false);
        assert!(app.visual.debug_bounds("mode-slider").is_none());
        app.assert_no_more_frames();
        app.advance(25);
        app.show(true);
        assert_eq!(app.view().current, Mode::Code);
        assert_eq!(app.selected(), Some(PanelEntry::Projects));
        app.assert_position(1.);
        app.assert_no_more_frames();

        app.set_mode(Mode::Work);
        assert_eq!(app.view().current, Mode::Work, "重新展示后仍应能正常切换");
        app.assert_position(1.);
        app.advance(50);
        app.assert_position(0.75_f32.powi(5));
        app.advance(150);
        app.assert_position(0.);
    }
}

#[gpui::test]
fn reducing_motion_settles_and_never_revives_an_old_slide(cx: &mut TestAppContext) {
    let mut app = Mounted::new(cx);
    app.set_mode(Mode::Code);
    app.advance(50);
    app.reduce_motion(true);
    app.assert_position(1.);
    app.assert_no_more_frames();
    app.reduce_motion(false);
    app.assert_position(1.);
    app.assert_no_more_frames();

    app.set_mode(Mode::Work);
    app.assert_position(1.);
    app.advance(50);
    app.assert_position(0.75_f32.powi(5));
    app.reduce_motion(true);
    app.assert_position(0.);
    app.set_mode(Mode::Code);
    app.assert_position(1.);
    app.assert_no_more_frames();
    app.reduce_motion(false);
    app.assert_position(1.);
    app.assert_no_more_frames();
    app.set_mode(Mode::Work);
    app.advance(200);
    app.assert_position(0.);
}
