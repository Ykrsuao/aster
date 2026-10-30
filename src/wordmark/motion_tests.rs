use std::{collections::HashSet, time::Duration};

use super::{Motion, Pixel, Track, BLOCK, HEIGHT, HOLD_MS, PADDING, PITCH, REBUILD_MS, WIDTH};

fn reference_hash(motion: &Motion, time: u64, sequence: usize) -> u32 {
    let tracks = &motion.rebuilds[sequence];
    let mut hash = 2_166_136_261_u32;
    for (cell, track) in motion.cells.iter().zip(tracks) {
        let position = if time >= REBUILD_MS {
            cell.position
        } else {
            track
                .events
                .iter()
                .take_while(|event| event.at <= time)
                .last()
                .map_or(track.origin, |event| event.position)
        };
        for value in [(position.x + 4) as u32, (position.y + 4) as u32, 1] {
            hash = (hash ^ value).wrapping_mul(16_777_619);
        }
    }
    hash
}

fn boundaries(tracks: &[Track]) -> Vec<u64> {
    let mut result = vec![0, REBUILD_MS];
    for track in tracks {
        result.extend(track.events.iter().map(|event| event.at));
    }
    result.sort_unstable();
    result.dedup();
    result
}

#[test]
fn every_event_matches_the_approved_javascript_reference() {
    let motion = Motion::new();
    assert_eq!(motion.cells.len(), 248);
    // 独立执行已确认 HTML 得到的全轨迹校验值，包含每个事件时刻、每颗方块位置及可见性。
    // 变异：修改重建事件时刻，或改动 preferences 的上下分界，都会改变这些值；四个字形
    // 宽度都是偶数，把中线改成整数除法在这组字形上测不出来。
    let expected = [
        (50, 4_078_415_120),
        (49, 1_582_885_312),
        (49, 1_788_924_390),
    ];
    for (sequence, &(count, expected_hash)) in expected.iter().enumerate() {
        let times = boundaries(&motion.rebuilds[sequence]);
        assert_eq!(times.len(), count);
        let mut hash = 2_166_136_261_u32;
        for time in times {
            hash = (hash ^ time as u32).wrapping_mul(16_777_619);
            hash = (hash ^ reference_hash(&motion, time, sequence)).wrapping_mul(16_777_619);
        }
        assert_eq!(hash, expected_hash, "轨迹 {sequence} 与已确认动画不一致");
    }
}

#[test]
fn pixels_stay_distinct_and_inside_the_animated_canvas_at_every_change() {
    let motion = Motion::new();
    for (sequence, tracks) in motion.rebuilds.iter().enumerate() {
        let start = HOLD_MS + sequence as u64 * (REBUILD_MS + HOLD_MS);
        for time in boundaries(tracks) {
            for time in [time.saturating_sub(1), time] {
                let frame = motion.frame_at(Duration::from_millis(start + time), false);
                assert_eq!(
                    frame.cells.iter().collect::<HashSet<_>>().len(),
                    frame.cells.len()
                );
                for position in frame.cells {
                    let x = PADDING + position.x as f32 * PITCH;
                    let y = PADDING + position.y as f32 * PITCH;
                    assert!(x >= 0.0 && x + BLOCK <= WIDTH);
                    assert!(y >= 0.0 && y + BLOCK <= HEIGHT);
                }
                assert!(frame.next_change.unwrap() > Duration::ZERO);
            }
        }
    }
}

#[test]
fn starts_complete_holds_then_rotates_the_three_rebuilds() {
    assert_eq!((HOLD_MS, REBUILD_MS), (5000, 2400));
    let motion = Motion::new();
    let settled: Vec<Pixel> = motion.cells.iter().map(|cell| cell.position).collect();
    for start in [
        0,
        HOLD_MS + REBUILD_MS,
        HOLD_MS + (REBUILD_MS + HOLD_MS) + REBUILD_MS,
        HOLD_MS + 2 * (REBUILD_MS + HOLD_MS) + REBUILD_MS,
    ] {
        for offset in [0, HOLD_MS - 1] {
            let frame = motion.frame_at(Duration::from_millis(start + offset), false);
            assert_eq!(frame.cells, settled);
            assert_eq!(
                frame.next_change,
                Some(Duration::from_millis(HOLD_MS - offset))
            );
        }
    }
    for round in 0..3_u64 {
        let start = HOLD_MS + round * (REBUILD_MS + HOLD_MS);
        let a = motion.frame_at(Duration::from_millis(start + 500), false);
        let b = motion.frame_at(
            Duration::from_millis(start + 500 + 3 * (REBUILD_MS + HOLD_MS)),
            false,
        );
        assert_eq!(a.cells, b.cells);
        assert_eq!(a.next_change, b.next_change);
        assert_ne!(a.cells, settled);
    }
    let time = Duration::from_secs(60 * 60 * 24 * 365 * 20);
    assert!(motion.frame_at(time, false).next_change.unwrap() > Duration::ZERO);
}

#[test]
fn reduced_motion_is_complete_and_has_no_wakeup() {
    let motion = Motion::new();
    let settled: Vec<_> = motion.cells.iter().map(|cell| cell.position).collect();
    for time in [0, 100, HOLD_MS - 1, HOLD_MS, HOLD_MS + 500, 30_000] {
        let frame = motion.frame_at(Duration::from_millis(time), true);
        assert_eq!(frame.cells, settled);
        assert_eq!(frame.next_change, None);
    }
}

#[test]
fn submillisecond_sampling_keeps_the_same_deadline() {
    let motion = Motion::new();
    for time in [100, HOLD_MS + 100, HOLD_MS + REBUILD_MS + 100] {
        let start = Duration::from_millis(time);
        let next = motion.frame_at(start, false).next_change.unwrap();
        let later = start + Duration::from_micros(750);
        assert_eq!(
            start + next,
            later + motion.frame_at(later, false).next_change.unwrap()
        );
    }
}
