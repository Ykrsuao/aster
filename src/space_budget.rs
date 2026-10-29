//! 主内容空间预算:量到的主内容宽度怎么分给本页的主要内容、右面板与左面板。
//!
//! 纯决策(不碰 `Context`/`Entity`/`Window`,同 `edge_gesture.rs` / `resize_drag.rs` 的抽法):
//! 输入「主内容现在多宽、在哪一页、右面板开着吗、是不是全屏」,输出「左面板要不要立即让位」
//! 与「右面板普通模式最多多宽」。
//!
//! **为什么收成一处**(2026-10-14):这条规则原先散在四个模块——按页的主区下限在 `app.rs`、
//! 右面板最小占位在 `RightPanel::minimum_content_width`、普通上限在 `right_panel/layout.rs`、
//! 输入卡下限在 `ai_input.rs`,真正的「要不要让左面板让位」写在 `app.rs` 测量 canvas 的
//! 匿名闭包里,只能起整窗来测。两条结论共用同一组数(右面板 360、输入区下限),分开放就会
//! 改了一个漏了另一个。
//!
//! 仍然**不变**的两条既有决定,都在调用侧:宽度由主内容内的 `canvas` 实测(扣过左面板与
//! 边栏,不另推窗口几何,接受一帧延迟,见 docs/architecture/panels.md);左面板让位后窗口
//! 变宽**不自动重开**,否则临界宽度附近会来回开合。

use crate::ai_input::INPUT_MIN_WIDTH;
use crate::page::Page;
use crate::right_panel::layout::{MAX_WIDTH as RIGHT_MAX_W, MIN_WIDTH as RIGHT_MIN_W};

/// 右面板普通模式最多占主内容宽度的比例。
const RIGHT_MAX_FRACTION: f32 = 0.6;

/// 预算关心的右面板状态。只有「开着且全屏」会豁免小窗规则——全屏有意盖住输入区。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RightPanelState {
    /// 目标态是否展开(收回途中已算关)。
    pub open: bool,
    pub fullscreen: bool,
}

/// 一次分配的结论。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Allocation {
    /// 放不下本页主要内容与普通右面板,左面板要立即让出占位。
    pub release_sidebar: bool,
    /// 右面板普通模式的宽度上限(全屏期间用来收窄退出后要回到的普通宽度)。
    pub right_normal_max: f32,
}

/// 按量到的主内容宽度分配空间。
pub fn allocate(content_width: f32, page: Page, right: RightPanelState) -> Allocation {
    let primary = primary_min_width(page);
    let required = if right.open && right.fullscreen {
        0.
    } else {
        primary + if right.open { RIGHT_MIN_W } else { 0. }
    };
    Allocation {
        // 本页没有要护的主内容时,左面板永远不必让位。
        release_sidebar: primary > 0. && content_width < required,
        right_normal_max: right_normal_max(content_width, primary),
    }
}

/// 本页主要内容至少要多宽。
///
/// **穷尽 match 而不是「有没有内容」的谓词**(理由同 `page.rs` 的头注释):加页时编译器会
/// 在这里点一次「这一页要多宽」。工作台与知识库当前是空白纸,不占预算。
fn primary_min_width(page: Page) -> f32 {
    match page {
        Page::Agent => INPUT_MIN_WIDTH,
        Page::Workbench | Page::Library => 0.,
    }
}

/// 主内容宽度的 60%(向下取整),夹在右面板自身的 360–900 之间,再给本页主要内容留出下限。
/// 右面板自身不小于 360;连两者下限都放不下时,由 [`Allocation::release_sidebar`] 让左面板让位。
fn right_normal_max(content_width: f32, primary_min_width: f32) -> f32 {
    (content_width * RIGHT_MAX_FRACTION)
        .floor()
        .clamp(RIGHT_MIN_W, RIGHT_MAX_W)
        .min((content_width - primary_min_width).max(RIGHT_MIN_W))
}

#[cfg(test)]
mod tests {
    use super::{allocate, Allocation, RightPanelState, INPUT_MIN_WIDTH, RIGHT_MIN_W};
    use crate::page::Page;

    const CLOSED: RightPanelState = RightPanelState {
        open: false,
        fullscreen: false,
    };
    const OPEN: RightPanelState = RightPanelState {
        open: true,
        fullscreen: false,
    };
    const FULLSCREEN: RightPanelState = RightPanelState {
        open: true,
        fullscreen: true,
    };

    /// Agent 页 + 普通右面板的临界宽度:输入区下限 + 右面板最小宽。
    const AGENT_WITH_PANEL: f32 = INPUT_MIN_WIDTH + RIGHT_MIN_W;

    fn releases(width: f32, page: Page, right: RightPanelState) -> bool {
        allocate(width, page, right).release_sidebar
    }

    #[test]
    fn agent_page_releases_the_sidebar_only_below_input_plus_an_open_panel() {
        assert!(releases(AGENT_WITH_PANEL - 1., Page::Agent, OPEN));
        assert!(!releases(AGENT_WITH_PANEL, Page::Agent, OPEN));
        // 右面板关着时只护输入区。
        assert!(!releases(AGENT_WITH_PANEL - 1., Page::Agent, CLOSED));
        assert!(releases(INPUT_MIN_WIDTH - 1., Page::Agent, CLOSED));
        assert!(!releases(INPUT_MIN_WIDTH, Page::Agent, CLOSED));
    }

    /// 全屏有意盖住输入区,不要求两者并排;退出全屏后同一宽度重新触发让位。
    #[test]
    fn fullscreen_is_exempt_and_leaving_it_applies_the_rule_again() {
        assert!(!releases(300., Page::Agent, FULLSCREEN));
        assert!(releases(300., Page::Agent, OPEN));
        // 全屏标志只在面板开着时算数。
        let closed_fullscreen = RightPanelState {
            open: false,
            fullscreen: true,
        };
        assert!(releases(
            INPUT_MIN_WIDTH - 1.,
            Page::Agent,
            closed_fullscreen
        ));
    }

    /// 空白页不护主内容:多窄都不让位;回到 Agent 页同一宽度才让位。
    #[test]
    fn blank_pages_never_release_the_sidebar() {
        for page in [Page::Workbench, Page::Library] {
            for right in [CLOSED, OPEN, FULLSCREEN] {
                assert!(!releases(100., page, right), "{page:?} {right:?}");
            }
        }
        assert!(releases(100., Page::Agent, OPEN));
    }

    #[test]
    fn the_normal_limit_tracks_main_content_and_caps_at_900() {
        for (content_width, expected) in [
            (400., 360.),
            (500., 360.),
            (800., 480.),
            (1000., 600.),
            (1200., 720.),
            (1500., 900.),
            (1600., 900.),
            (3840., 900.),
        ] {
            assert_eq!(
                allocate(content_width, Page::Workbench, OPEN).right_normal_max,
                expected
            );
        }
    }

    /// Agent 页在 60% 之内再扣除输入区下限,但右面板自身仍不小于 360。
    #[test]
    fn agent_page_reserves_the_input_inside_the_normal_limit() {
        let max = |width| allocate(width, Page::Agent, OPEN).right_normal_max;
        assert_eq!(max(1600.), 900.);
        assert_eq!(max(800.), 800. - INPUT_MIN_WIDTH);
        assert_eq!(max(500.), RIGHT_MIN_W);
        // 上限与开合、全屏无关:全屏期间收窄的正是退出后要回到的普通宽度。
        for right in [CLOSED, FULLSCREEN] {
            assert_eq!(
                allocate(800., Page::Agent, right).right_normal_max,
                max(800.)
            );
        }
    }

    #[test]
    fn a_comfortable_window_needs_no_release() {
        assert_eq!(
            allocate(1320., Page::Agent, OPEN),
            Allocation {
                release_sidebar: false,
                right_normal_max: 792.,
            }
        );
    }
}
