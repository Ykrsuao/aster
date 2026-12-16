//! 左缘自动展开手势:**纯决策**,不碰 gpui 的 Context / Entity / Window。
//! 输入鼠标位置、当前目标展开态与弹层占用标记,输出左栏该展开、收回还是保持。
//!
//! 抽出来是为了能单测——几条交互规则(累计阈值、收回线迟滞、反向不留负债、瞬移过滤、
//! 弹层期间保持)每一条都是踩坑换来的,放在独立纯逻辑层就能直接做单元与变异验证。

use gpui::{point, Pixels, Point};

use crate::chrome::BAR_SIZE;

/// 边缘触发区宽度,与左栏同宽——触发区正好盖住展开后左栏占的那一条。
const TRIGGER: f32 = BAR_SIZE;
/// 收回线:鼠标距左缘超过该距离才收回;触发区与收回线之间是保持带,轻微移出栏体不抖。
const RELEASE: f32 = 40.;
/// 展开所需的净位移:在触发区内朝左缘累计移动超过该距离才展开。
/// 过滤纵向路过左缘柱、贴边斜行与手抖。
const EXPAND_TRAVEL: f32 = 8.;
/// 单事件瞬移阈值:窗内真实移动(含快甩)经帧合并后单事件不会超过它;
/// 鼠标离窗再入、或被弹窗遮罩挡住一段时间后,首个事件的增量是
/// 「出口点→入口点」的虚构大位移,一次就能凑满 EXPAND_TRAVEL 造成
/// 「路过就弹栏」。超阈值按瞬移处理,不参与累计,但仍按位置做收回检查。
const TELEPORT: f32 = 300.;

/// 一次鼠标移动之后左栏该做的事。三态穷尽,**互斥由类型保证**。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum EdgeAction {
    /// 什么都不做(既没攒够展开阈值,也没越过收回线)。
    #[default]
    Leave,
    Expand,
    Collapse,
}

/// 左缘展开手势的累计状态。由根视图持有,每个 mouse-move 喂一次。
#[derive(Default)]
pub struct EdgeGesture {
    /// 上一次鼠标位置,用于算移动增量。
    last: Option<Point<f32>>,
    /// 触发区内朝左缘的净位移(≥0,越大越接近展开);离区或反向即清零。
    travel: f32,
}

impl EdgeGesture {
    pub fn new() -> Self {
        Self::default()
    }

    /// 处理一次鼠标移动。首个事件只记位置不决策——没有上一点就算不出增量。
    ///
    /// - **展开**:在左缘触发区内、朝左累计净移动超过 [`EXPAND_TRAVEL`] 才展开。
    /// - **收回**:越过距左缘 [`RELEASE`] 的收回线才收,轻微移出不抖。
    /// - **弹层期间保持**:菜单或对话框激活时只跟踪真实位置并清空累计,不改变左栏显隐。
    pub fn on_move(
        &mut self,
        pos: Point<Pixels>,
        target_open: bool,
        popup_active: bool,
    ) -> EdgeAction {
        let pos = point(f32::from(pos.x), f32::from(pos.y));
        let Some(last) = self.last.replace(pos) else {
            return EdgeAction::Leave;
        };
        // 弹层操作期间只跟踪真实位置,不积攒推动距离,也不收回菜单依附的左栏。
        if popup_active {
            self.travel = 0.;
            return EdgeAction::Leave;
        }
        let dx = pos.x - last.x;
        let dy = pos.y - last.y;
        let teleport = dx.abs() > TELEPORT || dy.abs() > TELEPORT;
        let distance = pos.x;

        if target_open {
            self.travel = 0.;
            return if distance > RELEASE {
                EdgeAction::Collapse
            } else {
                EdgeAction::Leave
            };
        }

        if distance >= TRIGGER || teleport {
            self.travel = 0.;
            return EdgeAction::Leave;
        }

        let toward = -dx;
        self.travel = (self.travel + toward).max(0.);
        if self.travel > EXPAND_TRAVEL {
            self.travel = 0.;
            EdgeAction::Expand
        } else {
            EdgeAction::Leave
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    /// 喂一串路径点,返回最后一次移动的决策。首点只建基线(不决策)。
    fn walk(gesture: &mut EdgeGesture, open: bool, path: &[(f32, f32)]) -> EdgeAction {
        walk_with_popup(gesture, open, false, path)
    }

    fn walk_with_popup(
        gesture: &mut EdgeGesture,
        open: bool,
        popup_active: bool,
        path: &[(f32, f32)],
    ) -> EdgeAction {
        let mut action = EdgeAction::Leave;
        for &(x, y) in path {
            action = gesture.on_move(point(px(x), px(y)), open, popup_active);
        }
        action
    }

    /// 朝左缘持续推进,累计过阈值就展开。这是基准行为,先钉住它。
    #[test]
    fn pushing_into_the_left_edge_expands_it() {
        let mut gesture = EdgeGesture::new();
        // 起点 20 已在触发区内(31),朝左推 10px > EXPAND_TRAVEL 8
        let action = walk(&mut gesture, false, &[(20., 400.), (10., 400.)]);
        assert_eq!(action, EdgeAction::Expand);
    }

    /// 贴着左缘竖着扫过去:一直在触发区内,但朝左净位移为 0,不该误唤。
    #[test]
    fn passing_along_the_left_edge_does_not_expand() {
        let mut gesture = EdgeGesture::new();
        let action = walk(
            &mut gesture,
            false,
            &[(15., 100.), (15., 200.), (15., 350.), (15., 600.)],
        );
        assert_eq!(action, EdgeAction::Leave);
    }

    /// 弹层打开后菜单里移动不会收回左栏,也不会把移动带到关闭后的下一次手势。
    #[test]
    fn popup_keeps_rail_open_and_resets_travel() {
        let mut gesture = EdgeGesture::new();
        walk(&mut gesture, true, &[(15., 500.)]);
        let held = walk_with_popup(&mut gesture, true, true, &[(120., 500.), (260., 500.)]);
        assert_eq!(held, EdgeAction::Leave);

        let mut closed = EdgeGesture::new();
        walk(&mut closed, false, &[(25., 400.)]);
        assert_eq!(
            walk_with_popup(&mut closed, false, true, &[(18., 400.), (10., 400.)]),
            EdgeAction::Leave,
            "弹层激活时朝左推不能唤出左栏"
        );
        // 弹层关闭后只再左移 2px,不能继承弹层期间的累计。
        assert_eq!(
            closed.on_move(point(px(8.), px(400.)), false, false),
            EdgeAction::Leave
        );
    }

    /// 瞬移过滤:从窗右直接跳进左缘触发区(>300px),单次增量很大,但那是离窗再入或
    /// 弹窗解冻的虚构增量,不能触发。
    #[test]
    fn teleporting_into_the_trigger_zone_is_ignored() {
        let mut gesture = EdgeGesture::new();
        let action = walk(&mut gesture, false, &[(800., 400.), (10., 400.)]);
        assert_eq!(action, EdgeAction::Leave);
    }

    /// 反向即清零,且**不留负债**(clamp 到 0):向右退出一段再向左推 9px,依然能展开。
    /// 若不做 `.max(0.)`,先向右移 15px 会留下 -15 负债,再左推 9px 仍不到 0,手感是「推不动」。
    #[test]
    fn reversing_clears_travel_without_leaving_debt() {
        let mut gesture = EdgeGesture::new();
        let action = walk(
            &mut gesture,
            false,
            &[(10., 400.), (25., 400.), (15., 400.)],
        );
        assert_eq!(action, EdgeAction::Expand);
    }

    /// 反向移动会抵消先前的净位移,不会把多段不连续的靠近偷偷拼满阈值。
    #[test]
    fn reversing_subtracts_from_prior_progress() {
        let mut gesture = EdgeGesture::new();
        // 先左移 6,再右退 4(净剩 2),再左移 5(净 7 ≤ 8):不能展开。
        let action = walk(
            &mut gesture,
            false,
            &[(28., 400.), (22., 400.), (26., 400.), (21., 400.)],
        );
        assert_eq!(action, EdgeAction::Leave);
    }

    /// 目标态已收回(收回动画途中)后再次朝左推,可以立刻反向重新展开。
    #[test]
    fn a_closing_rail_can_re_expand_immediately() {
        let mut gesture = EdgeGesture::new();
        let action = walk(&mut gesture, false, &[(20., 400.), (10., 400.)]);
        assert_eq!(action, EdgeAction::Expand);
    }

    /// 移出触发区后再回来:之前攒的位移必须清零,不能把两次不相连的靠近拼成一次推动。
    #[test]
    fn leaving_the_trigger_zone_resets_accumulated_travel() {
        let mut gesture = EdgeGesture::new();
        // 28→22 攒了 6;跳到 50(离区)应清零;回 26→22 只剩 4,加起来虽是 10 但不该展开。
        let action = walk(
            &mut gesture,
            false,
            &[
                (28., 400.),
                (22., 400.),
                (50., 400.),
                (26., 400.),
                (22., 400.),
            ],
        );
        assert_eq!(action, EdgeAction::Leave);
    }

    /// 瞬移跳过展开累计,但**不**跳过收回检查:左栏开着、鼠标一下子跳到窗口右侧,
    /// 必须照样收回,不能让栏永久卡在展开态。
    #[test]
    fn teleporting_away_still_collapses_an_open_edge() {
        let mut gesture = EdgeGesture::new();
        let action = walk(&mut gesture, true, &[(15., 400.), (800., 400.)]);
        assert_eq!(action, EdgeAction::Collapse);
    }

    /// 收回线迟滞:在触发区(31)与收回线(40)之间轻微移出不收回,越过 40 才收。
    #[test]
    fn hysteresis_keeps_open_edge_until_past_release_line() {
        let mut gesture = EdgeGesture::new();
        let held = walk(&mut gesture, true, &[(15., 400.), (35., 400.)]);
        assert_eq!(held, EdgeAction::Leave, "距边 35 还在保持带内,不该收");

        let released = gesture.on_move(point(px(45.), px(400.)), true, false);
        assert_eq!(released, EdgeAction::Collapse, "距边 45 越过收回线,该收");
    }

    /// 恰好踩在边界上的点:触发区严格 `< 31`,收回线严格 `> 40`,推动阈值严格 `> 8`。
    #[test]
    fn boundary_values_follow_strict_inequalities() {
        let mut gesture = EdgeGesture::new();
        assert_eq!(
            walk(&mut gesture, false, &[(20., 400.), (12., 400.)]),
            EdgeAction::Leave,
            "正好推进 8px 不应触发,须严格大于 EXPAND_TRAVEL"
        );
        assert_eq!(
            gesture.on_move(point(px(11.), px(400.)), false, false),
            EdgeAction::Expand,
            "累计到 9px 后触发展开"
        );

        let mut boundary_release = EdgeGesture::new();
        assert_eq!(
            walk(&mut boundary_release, true, &[(15., 400.), (RELEASE, 400.)]),
            EdgeAction::Leave,
            "正好落在收回线 40px 上仍保持展开"
        );
        assert_eq!(
            boundary_release.on_move(point(px(RELEASE + 1.), px(400.)), true, false),
            EdgeAction::Collapse
        );
    }
}
