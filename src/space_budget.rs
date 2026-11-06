//! 主内容空间预算:量到的主内容宽度放不放得下本页的主要内容,放不下就让左面板让位。
//!
//! 纯决策(不碰 `Context`/`Entity`/`Window`,同 `edge_gesture.rs` / `resize_drag.rs` 的抽法):
//! 输入「主内容现在多宽、在哪一页」,输出「左面板要不要立即让位」。
//!
//! 两条相关决定在调用侧:宽度由主内容内的 `canvas` 实测(扣过左面板与边栏,不另推窗口
//! 几何,接受一帧延迟);左面板让位后窗口变宽**不自动重开**,否则临界宽度附近会来回开合。

use crate::ai_input::INPUT_MIN_WIDTH;
use crate::page::Page;

/// 主内容放不下本页主要内容时,左面板要立即让出占位。本页没有要护的内容时永远不必让位。
pub fn release_sidebar(content_width: f32, page: Page) -> bool {
    let primary = primary_min_width(page);
    primary > 0. && content_width < primary
}

/// 本页主要内容至少要多宽。
///
/// **穷尽 match 而不是「有没有内容」的谓词**(理由同 `page.rs` 的头注释):加页时编译器会
/// 在这里点一次「这一页要多宽」。工作台与知识库当前是空白纸,不占预算。
fn primary_min_width(page: Page) -> f32 {
    match page {
        Page::Agent => INPUT_MIN_WIDTH,
        Page::Workbench | Page::Library | Page::Schedule => 0.,
    }
}

#[cfg(test)]
mod tests {
    use super::{release_sidebar, INPUT_MIN_WIDTH};
    use crate::page::Page;

    #[test]
    fn the_agent_page_releases_the_sidebar_only_below_the_input_minimum() {
        assert!(release_sidebar(INPUT_MIN_WIDTH - 1., Page::Agent));
        assert!(!release_sidebar(INPUT_MIN_WIDTH, Page::Agent));
        assert!(!release_sidebar(1320., Page::Agent), "常规窗口不必让位");
    }

    /// 空白页不护主内容:多窄都不让位;回到 Agent 页同一宽度才让位。
    #[test]
    fn blank_pages_never_release_the_sidebar() {
        for page in [Page::Workbench, Page::Library, Page::Schedule] {
            assert!(!release_sidebar(100., page), "{page:?}");
        }
        assert!(release_sidebar(100., Page::Agent));
    }
}
