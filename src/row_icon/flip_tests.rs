//! 翻转的几何契约:整根手柄作固定轴,镜圈只经过一次侧面,翻到同样外观的背面就停。

use super::handle_flip_matrix;

fn project(delta: f32, [x, y]: [f32; 2]) -> [f32; 2] {
    let transform = handle_flip_matrix(delta);
    let [[xx, xy], [yx, yy]] = transform.rotation_scale;
    let [tx, ty] = transform.translation;
    [xx * x + xy * y + tx, yx * x + yy * y + ty]
}

fn assert_point_close(actual: [f32; 2], expected: [f32; 2]) {
    for axis in 0..2 {
        assert!(
            (actual[axis] - expected[axis]).abs() < 1e-5,
            "投影点 {actual:?} 应为 {expected:?}"
        );
    }
}

#[test]
fn the_entire_handle_axis_stays_fixed_throughout_the_flip() {
    for frame in 0..=360 {
        let delta = frame as f32 / 360.;
        for distance in [-6.5, -3., 0., 2., 6.5] {
            let on_handle = [distance, distance];
            assert_point_close(project(delta, on_handle), on_handle);
        }
    }
}

#[test]
fn the_lens_passes_edge_on_only_once() {
    // 跟踪垂直手柄的方向:从正面连续翻到背面,不能反向再翻一次。
    let mut previous = project(0., [4., -4.])[0];
    assert_eq!(previous, 4.);
    for frame in 1..=100 {
        let delta = frame as f32 / 100.;
        let current = project(delta, [4., -4.])[0];
        assert!(current <= previous, "镜圈在 {delta} 又往回翻了");
        previous = current;
    }
    assert_eq!(previous, -4.);
}

#[test]
fn the_midpoint_collapses_the_lens_onto_the_handle_axis() {
    // 每组点只在垂直手柄的方向上不同,侧视时必须投到同一轴点。
    for (point, on_handle) in [
        ([4., -4.], [0., 0.]),
        ([-4., 4.], [0., 0.]),
        ([5., -1.], [2., 2.]),
        ([-1., 5.], [2., 2.]),
    ] {
        assert_point_close(project(0.5, point), on_handle);
    }
}

#[test]
fn the_half_turn_shows_the_back_by_reflecting_across_the_handle() {
    // 180° 时宽度恢复,轴两侧交换;只做缩窄再展开会错过这个背面阶段。
    for (front, back) in [
        ([4., -2.], [-2., 4.]),
        ([-1., 5.], [5., -1.]),
        ([-6.5, 0.], [0., -6.5]),
    ] {
        assert_point_close(project(1., front), back);
    }
}

#[test]
fn the_flip_never_enlarges_the_lens_or_escapes_its_icon_box() {
    let half = crate::icon_asset::ICON_SIZE / 2.;
    for frame in 0..=360 {
        let delta = frame as f32 / 360.;
        for x in [-half, -half / 2., 0., half / 2., half] {
            for y in [-half, -half / 2., 0., half / 2., half] {
                let [u, v] = project(delta, [x, y]);
                assert!(
                    u * u + v * v <= x * x + y * y + 1e-4,
                    "{delta} 时 [{x}, {y}] 外扩到 [{u}, {v}]"
                );
                assert!(u.abs() <= half + 1e-5 && v.abs() <= half + 1e-5);
            }
        }
    }
}
