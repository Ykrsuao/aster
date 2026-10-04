//! 与已确认 OD 动效相同的整数网格轨迹；构建一次，逐事件采样。

use std::{collections::HashSet, time::Duration};

pub(super) const WIDTH: f32 = 255.0;
pub(super) const HEIGHT: f32 = 87.0;
pub(super) const PADDING: f32 = 16.0;
pub(super) const BLOCK: f32 = 3.0;
pub(super) const PITCH: f32 = 4.0;
const ASSEMBLY_MS: u64 = 2700;
const REBUILD_MS: u64 = 2400;
const HOLD_MS: u64 = 5000;

struct Glyph {
    x: i16,
    y: i16,
    rows: &'static [&'static str],
}

const GLYPHS: &[Glyph] = &[
    Glyph {
        x: 0,
        y: 0,
        rows: &[
            "#########...",
            "###########.",
            "##.......###",
            "##........##",
            "##........##",
            "##.......###",
            "###########.",
            "#########...",
            "##....###...",
            "##.....###..",
            "##......##..",
            "##......###.",
            "##.......###",
            "##........##",
        ],
    },
    Glyph {
        x: 15,
        y: 0,
        rows: &[
            "##", "##", "..", "..", "##", "##", "##", "##", "##", "##", "##", "##", "##", "##",
        ],
    },
    Glyph {
        x: 20,
        y: 4,
        rows: &[
            "##.......##",
            "##.......##",
            ".##.....##.",
            ".##.....##.",
            "..##...##..",
            "..##...##..",
            "...##.##...",
            "...#####...",
            "....###....",
            "....###....",
        ],
    },
    Glyph {
        x: 34,
        y: 4,
        rows: &[
            "##......##",
            "##......##",
            "##......##",
            "##......##",
            "##......##",
            "##......##",
            "##......##",
            ".##....###",
            ".#########",
            "..#####.##",
        ],
    },
    Glyph {
        x: 46,
        y: 4,
        rows: &[
            "..#######.",
            ".#########",
            "###.......",
            "##........",
            ".#######..",
            "..#######.",
            "........##",
            ".......###",
            "#########.",
            ".#######..",
        ],
    },
];

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Pixel {
    pub(super) x: i16,
    pub(super) y: i16,
}

impl Pixel {
    fn offset(self, delta: Self) -> Self {
        Self {
            x: self.x + delta.x,
            y: self.y + delta.y,
        }
    }

    fn distance(self, other: Self) -> i16 {
        (self.x - other.x).abs() + (self.y - other.y).abs()
    }

    fn allowed(self) -> bool {
        (-4..=59).contains(&self.x) && (-4..=17).contains(&self.y)
    }
}

struct Cell {
    position: Pixel,
    letter: usize,
    local_x: i16,
    local_y: i16,
}

impl Cell {
    fn preferences(&self) -> [Pixel; 4] {
        // 奇数宽字形的中线仍是半格，不能用整数除法把 v 的中央一列划到右半边。
        let dx = if self.local_x * 2 < GLYPHS[self.letter].rows[0].len() as i16 {
            -1
        } else {
            1
        };
        let dy = if self.local_y < 7 { -1 } else { 1 };
        let horizontal = Pixel { x: dx, y: 0 };
        let vertical = Pixel { x: 0, y: dy };
        let reverse_horizontal = Pixel { x: -dx, y: 0 };
        let reverse_vertical = Pixel { x: 0, y: -dy };
        if (self.local_x + self.local_y) % 2 == 1 {
            [horizontal, vertical, reverse_horizontal, reverse_vertical]
        } else {
            [vertical, horizontal, reverse_vertical, reverse_horizontal]
        }
    }
}

#[derive(Clone, Copy)]
struct Event {
    at: u64,
    position: Pixel,
}

struct Track {
    origin: Pixel,
    born: u64,
    events: Vec<Event>,
}

pub(super) struct Frame {
    /// 未出生的方块直接省略，渲染层无需了解轨迹状态。
    pub(super) cells: Vec<Pixel>,
    pub(super) next_change: Option<Duration>,
}

pub(super) struct Motion {
    cells: Vec<Cell>,
    assembly: Vec<Track>,
    rebuilds: [Vec<Track>; 3],
}

impl Motion {
    pub(super) fn new() -> Self {
        let mut cells = Vec::new();
        for (letter, glyph) in GLYPHS.iter().enumerate() {
            for (y, row) in glyph.rows.iter().enumerate() {
                for (x, bit) in row.bytes().enumerate() {
                    if bit == b'#' {
                        cells.push(Cell {
                            position: Pixel {
                                x: glyph.x + x as i16,
                                y: glyph.y + y as i16,
                            },
                            letter,
                            local_x: x as i16,
                            local_y: y as i16,
                        });
                    }
                }
            }
        }
        let assembly = make_assembly(&cells);
        let rebuilds = std::array::from_fn(|round| make_rebuild(&cells, round as i16));
        Self {
            cells,
            assembly,
            rebuilds,
        }
    }

    pub(super) fn frame_at(&self, elapsed: Duration, still: bool) -> Frame {
        if still {
            return Frame {
                cells: self.cells.iter().map(|cell| cell.position).collect(),
                next_change: None,
            };
        }
        // 用整数时间直接定位，长期运行或系统睡眠后也不逐轮追赶。
        let total = elapsed.as_millis();
        let (tracks, phase_ms, active_ms) = if total < (ASSEMBLY_MS + HOLD_MS) as u128 {
            (&self.assembly, total as u64, ASSEMBLY_MS)
        } else {
            let since_intro = total - (ASSEMBLY_MS + HOLD_MS) as u128;
            let cycle = (REBUILD_MS + HOLD_MS) as u128;
            (
                &self.rebuilds[(since_intro / cycle % 3) as usize],
                (since_intro % cycle) as u64,
                REBUILD_MS,
            )
        };
        let mut next = active_ms + HOLD_MS;
        let cells = if phase_ms >= active_ms {
            self.cells.iter().map(|cell| cell.position).collect()
        } else {
            tracks
                .iter()
                .filter_map(|track| {
                    if track.born > phase_ms {
                        next = next.min(track.born);
                        return None;
                    }
                    let mut position = track.origin;
                    for event in &track.events {
                        if event.at > phase_ms {
                            next = next.min(event.at);
                            break;
                        }
                        position = event.position;
                    }
                    Some(position)
                })
                .collect()
        };
        // 亚毫秒部分扣回，使频繁外部重绘不会把同一格的截止时间不断向后推。
        let remainder = Duration::from_nanos((elapsed.as_nanos() % 1_000_000) as u64);
        let wait = Duration::from_millis(next - phase_ms).saturating_sub(remainder);
        Frame {
            cells,
            next_change: Some(wait),
        }
    }
}

fn make_assembly(cells: &[Cell]) -> Vec<Track> {
    let mut positions: Vec<_> = cells.iter().map(|cell| cell.position).collect();
    let mut occupied: HashSet<_> = positions.iter().copied().collect();
    let mut distance = vec![0_i16; cells.len()];
    let mut order: Vec<_> = (0..cells.len()).collect();
    order.sort_by_key(|&id| {
        let cell = &cells[id];
        std::cmp::Reverse((cell.letter, cell.local_y, cell.local_x))
    });
    let mut ticks = Vec::new();
    for tick in 0..28 {
        let mut moves = Vec::new();
        for &id in &order {
            let cell = &cells[id];
            let desired = 1 + (cell.local_y + 2 * cell.local_x) % 4;
            let begin = (4 - cell.letter) as i16 * 3 + cell.local_y % 3 + cell.local_x % 2;
            if tick < begin || distance[id] >= desired {
                continue;
            }
            for delta in cell.preferences() {
                let target = positions[id].offset(delta);
                if !target.allowed()
                    || occupied.contains(&target)
                    || target.distance(cell.position) != distance[id] + 1
                {
                    continue;
                }
                moves.push((id, positions[id]));
                occupied.remove(&positions[id]);
                occupied.insert(target);
                positions[id] = target;
                distance[id] += 1;
                break;
            }
        }
        ticks.push(moves);
    }
    while ticks.last().is_some_and(Vec::is_empty) {
        ticks.pop();
    }
    let mut tracks: Vec<_> = positions
        .into_iter()
        .map(|origin| Track {
            origin,
            born: 0,
            events: Vec::new(),
        })
        .collect();
    for (k, moves) in ticks.into_iter().rev().enumerate() {
        let denominator = moves.len().saturating_sub(1).max(1) as f64;
        for (j, (id, position)) in moves.into_iter().rev().enumerate() {
            // 保留 JS 先除后乘再 floor 的顺序，少数时间点与整数比例相差 1ms。
            let at = 120 + k as u64 * 130 + (j as f64 / denominator * 80.0).floor() as u64;
            tracks[id].events.push(Event { at, position });
        }
    }
    for (id, track) in tracks.iter_mut().enumerate() {
        track.born = track
            .events
            .first()
            .map_or(cells[id].letter as u64 * 340 + 100, |event| event.at)
            .saturating_sub(100);
    }
    tracks
}

fn make_rebuild(cells: &[Cell], round: i16) -> Vec<Track> {
    let mut reserved: HashSet<_> = cells.iter().map(|cell| cell.position).collect();
    cells
        .iter()
        .map(|cell| {
            let mut track = Track {
                origin: cell.position,
                born: 0,
                events: Vec::new(),
            };
            if (cell.local_x + cell.local_y) % 3 != round {
                return track;
            }
            let mut path = Vec::new();
            let mut position = cell.position;
            for step in 0..1 + (cell.local_x + cell.local_y) % 2 {
                let target = cell
                    .preferences()
                    .into_iter()
                    .map(|delta| position.offset(delta))
                    .find(|target| {
                        target.allowed()
                            && !reserved.contains(target)
                            && target.distance(cell.position) == step + 1
                    });
                let Some(target) = target else {
                    break;
                };
                reserved.insert(target);
                path.push(target);
                position = target;
            }
            if path.is_empty() {
                return track;
            }
            let start =
                120 + cell.letter as u64 * 360 + ((cell.local_x + cell.local_y) % 4) as u64 * 35;
            for (i, &position) in path.iter().enumerate() {
                track.events.push(Event {
                    at: start + i as u64 * 110,
                    position,
                });
            }
            let back = std::iter::once(cell.position)
                .chain(path[..path.len() - 1].iter().copied())
                .collect::<Vec<_>>();
            for (i, position) in back.into_iter().rev().enumerate() {
                track.events.push(Event {
                    at: start + (path.len() + i) as u64 * 110 + 90,
                    position,
                });
            }
            track
        })
        .collect()
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
