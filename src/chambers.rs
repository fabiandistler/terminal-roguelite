use super::{HEIGHT, Point, RunRandom, WIDTH, inside};

const FORMATIONS: [&[Point]; 9] = [
    &[Point(368.0, 166.0), Point(630.0, 420.0)],
    &[
        Point(385.0, 204.0),
        Point(504.0, 272.0),
        Point(628.0, 336.0),
    ],
    &[
        Point(356.0, 145.0),
        Point(348.0, 435.0),
        Point(531.0, 300.0),
    ],
    &[
        Point(371.0, 300.0),
        Point(505.0, 300.0),
        Point(641.0, 300.0),
    ],
    &[
        Point(373.0, 159.0),
        Point(592.0, 153.0),
        Point(379.0, 441.0),
        Point(595.0, 450.0),
    ],
    &[Point(328.0, 122.0), Point(667.0, 475.0)],
    &[
        Point(334.0, 201.0),
        Point(442.0, 375.0),
        Point(563.0, 210.0),
        Point(666.0, 389.0),
    ],
    &[
        Point(413.0, 139.0),
        Point(413.0, 301.0),
        Point(413.0, 461.0),
        Point(617.0, 226.0),
        Point(617.0, 391.0),
    ],
    &[
        Point(336.0, 307.0),
        Point(475.0, 151.0),
        Point(654.0, 215.0),
        Point(621.0, 405.0),
        Point(440.0, 457.0),
    ],
];

const SLOTS: [Point; 8] = [
    Point(786.0, 125.0),
    Point(874.0, 207.0),
    Point(788.0, 303.0),
    Point(871.0, 398.0),
    Point(783.0, 483.0),
    Point(543.0, 92.0),
    Point(474.0, 501.0),
    Point(351.0, 329.0),
];

pub(super) const LAYOUT_COUNT: usize = FORMATIONS.len();

pub(super) fn pillars(layout: usize, random: &mut RunRandom) -> Vec<Point> {
    let reflect_x = random.index(2) == 1;
    let reflect_y = random.index(2) == 1;
    FORMATIONS[layout]
        .iter()
        .map(|&Point(x, y)| {
            let x = if reflect_x { WIDTH - x } else { x };
            let y = if reflect_y { HEIGHT - y } else { y };
            jitter(Point(x, y), 16, random)
        })
        .collect()
}

pub(super) fn enemy_positions(
    pillars: &[Point],
    enemy_count: usize,
    opening: bool,
    random: &mut RunRandom,
) -> Vec<Point> {
    let mut slots = SLOTS;
    let slots = if opening {
        &mut slots[..5]
    } else {
        &mut slots[..]
    };
    random.shuffle(slots);
    slots
        .iter()
        .map(|&slot| jitter(slot, 19, random))
        .filter(|&position| inside(position, pillars))
        .take(enemy_count)
        .collect()
}

pub(super) fn warden_position(random: &mut RunRandom) -> Point {
    Point(797.0, [161.0, 300.0, 439.0][random.index(3)])
}

fn jitter(Point(x, y): Point, radius: usize, random: &mut RunRandom) -> Point {
    let mut offset = || random.index(radius * 2 + 1) as f32 - radius as f32;
    Point(x + offset(), y + offset())
}
