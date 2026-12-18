use std::cell::RefCell;

mod combat;

const WIDTH: f32 = 1000.0;
const HEIGHT: f32 = 600.0;
const START: Point = Point(105.0, 300.0);
const ROOM_COUNT: usize = 7;
const PILLARS: [[Point; 2]; ROOM_COUNT] = [
    [Point(390.0, 185.0), Point(630.0, 425.0)],
    [Point(375.0, 410.0), Point(650.0, 175.0)],
    [Point(340.0, 185.0), Point(340.0, 420.0)],
    [Point(465.0, 303.0), Point(660.0, 125.0)],
    [Point(405.0, 296.0), Point(565.0, 296.0)],
    [Point(575.0, 190.0), Point(575.0, 415.0)],
    [Point(385.0, 143.0), Point(545.0, 450.0)],
];

#[derive(Clone, Copy, Default)]
struct Point(f32, f32);

impl Point {
    fn offset(self, other: Self) -> Self {
        Self(self.0 - other.0, self.1 - other.1)
    }

    fn length(self) -> f32 {
        self.0.hypot(self.1)
    }

    fn unit(self) -> Self {
        let length = self.length();
        if length > 0.0001 {
            Self(self.0 / length, self.1 / length)
        } else {
            Self::default()
        }
    }

    fn travel(self, direction: Self, distance: f32) -> Self {
        Self(
            self.0 + direction.0 * distance,
            self.1 + direction.1 * distance,
        )
    }
}

#[derive(Clone, Copy)]
struct Enemy {
    position: Point,
    health: f32,
    kind: u8,
    windup: f32,
    cooldown: f32,
    target: Point,
    attack: u8,
    attack_count: usize,
}

impl Enemy {
    fn new(position: Point, kind: u8) -> Self {
        Self {
            position,
            health: [38.0, 21.0, 155.0, 230.0][usize::from(kind)],
            kind,
            windup: 0.0,
            cooldown: 1.8,
            target: position,
            attack: 0,
            attack_count: 0,
        }
    }
}

struct Shot {
    position: Point,
    direction: Point,
    life: f32,
}

struct Game {
    room: usize,
    layout: usize,
    layouts: [usize; ROOM_COUNT],
    random: RunRandom,
    player: Point,
    aim: Point,
    health: f32,
    max_health: f32,
    invulnerable: f32,
    cooldown: f32,
    strike: f32,
    dash: combat::Dash,
    dash_recharge: f32,
    ranged: bool,
    state: u8,
    inventory: [u8; 4],
    parts: [usize; 3],
    enemies: Vec<Enemy>,
    defeated: u32,
    shots: Vec<Shot>,
    hostile_shots: Vec<combat::HostileShot>,
    loot: Vec<(Point, usize)>,
    relics: Relics,
    rewards: Option<[Reward; 3]>,
    reward_pending: bool,
}

impl Game {
    fn new() -> Self {
        Self::seeded(0, 0)
    }

    fn seeded(seed: u32, boon: u32) -> Self {
        let mut random = RunRandom(u64::from(seed));
        let mut layouts = std::array::from_fn(|layout| layout);
        random.shuffle(&mut layouts);
        let max_health = if boon == 1 { 120.0 } else { 100.0 };
        let mut game = Self {
            room: 0,
            layout: 0,
            layouts,
            random,
            player: START,
            aim: Point(1.0, 0.0),
            health: max_health,
            max_health,
            invulnerable: 0.0,
            cooldown: 0.0,
            strike: 0.0,
            dash: combat::Dash::default(),
            dash_recharge: if boon == 3 { 0.75 } else { 1.0 },
            ranged: false,
            state: 0,
            inventory: [0; 4],
            parts: [0; 3],
            enemies: Vec::new(),
            defeated: 0,
            shots: Vec::new(),
            hostile_shots: Vec::new(),
            loot: Vec::new(),
            relics: Relics {
                attack: if boon == 2 { 5.0 } else { 0.0 },
                speed: 0.0,
                guard: 0.0,
                haste: 1.0,
            },
            rewards: None,
            reward_pending: false,
        };
        game.enter(0);
        game
    }

    fn enter(&mut self, room: usize) {
        self.room = room;
        self.layout = self.layouts[room];
        self.player = START;
        self.invulnerable = 0.0;
        self.cooldown = 0.0;
        self.strike = 0.0;
        self.dash = combat::Dash::default();
        self.shots.clear();
        self.hostile_shots.clear();
        self.reward_pending = false;
        self.rewards = if room == ROOM_COUNT - 1 {
            None
        } else {
            let mut relics = [
                Reward::Heart,
                Reward::Power,
                Reward::Stride,
                Reward::Guard,
                Reward::Haste,
            ];
            self.random.shuffle(&mut relics);
            Some([Reward::Mend, relics[0], relics[1]])
        };
        self.enemies = match room {
            3 => vec![Enemy::new(Point(765.0, 300.0), 2)],
            6 => vec![Enemy::new(Point(765.0, 300.0), 3)],
            _ => {
                let enemy_count = [2, 3, 3, 1, 4, 4, 1][room];
                let melee_count = 1 + self.random.index(enemy_count - 1);
                let mut positions = [
                    Point(750.0, 160.0),
                    Point(815.0, 245.0),
                    Point(735.0, 365.0),
                    Point(830.0, 455.0),
                ];
                self.random.shuffle(&mut positions);
                positions
                    .into_iter()
                    .take(enemy_count)
                    .enumerate()
                    .map(|(index, position)| Enemy::new(position, u8::from(index >= melee_count)))
                    .collect()
            }
        };
        self.loot = match room {
            0 => vec![(Point(205.0, 300.0), 1)],
            1 => vec![(Point(200.0, 200.0), 2)],
            _ => Vec::new(),
        };
    }

    fn update(&mut self, dt: f32, movement: Point, aim: Point) {
        if self.state != 0 || self.reward_pending {
            return;
        }
        let was_at_exit = self.at_exit();
        self.advance_movement(dt, movement);
        self.cooldown -= dt;
        self.invulnerable = (self.invulnerable - dt).max(0.0);
        self.strike = (self.strike - dt).max(0.0);

        if aim.length() > 0.1 {
            self.aim = aim.unit();
            if self.cooldown <= 0.0 {
                self.attack();
            }
        }
        self.advance_shots(dt);
        self.advance_enemies(dt);
        self.advance_hostile_shots(dt);
        self.enemies.retain(|enemy| {
            if enemy.health <= 0.0 {
                self.defeated += 1;
                self.loot
                    .push((enemy.position, if enemy.kind == 1 { 2 } else { 3 }));
                return false;
            }
            true
        });
        self.loot.retain(|(position, material)| {
            if self.player.offset(*position).length() < 36.0 {
                self.inventory[*material] = self.inventory[*material].saturating_add(1);
                return false;
            }
            true
        });

        if self.health <= 0.0 {
            self.state = 1;
        } else if self.enemies.is_empty() {
            if self.room == ROOM_COUNT - 1 {
                self.state = 2;
            } else if self.rewards.is_some() {
                self.reward_pending = true;
                self.shots.clear();
                self.hostile_shots.clear();
            } else if !was_at_exit && self.at_exit() {
                self.enter(self.room + 1);
            }
        }
    }

    fn at_exit(&self) -> bool {
        self.player.0 > 929.0 && (self.player.1 - 300.0).abs() < 65.0
    }

    fn reward_option(&self, index: usize) -> u32 {
        if !self.reward_pending {
            return 0;
        }
        self.rewards
            .as_ref()
            .and_then(|rewards| rewards.get(index))
            .map_or(0, |reward| *reward as u32)
    }

    fn choose_reward(&mut self, index: usize) {
        if !self.reward_pending {
            return;
        }
        let Some(&reward) = self.rewards.as_ref().and_then(|rewards| rewards.get(index)) else {
            return;
        };
        match reward {
            Reward::Mend => self.health = (self.health + 36.0).min(self.max_health),
            Reward::Heart => {
                self.max_health += 15.0;
                self.health += 15.0;
            }
            Reward::Power => self.relics.attack += 5.0,
            Reward::Stride => self.relics.speed += 28.0,
            Reward::Guard => self.relics.guard += 3.0,
            Reward::Haste => self.relics.haste *= 0.88,
        }
        self.rewards = None;
        self.reward_pending = false;
    }

    fn equip(&mut self, slot: usize, material: usize) {
        if self.state != 0
            || !self.enemies.is_empty()
            || slot >= self.parts.len()
            || material >= self.inventory.len()
            || material == self.parts[slot]
            || self.inventory[material] == 0
        {
            return;
        }
        self.inventory[material] -= 1;
        let old_material = std::mem::replace(&mut self.parts[slot], material);
        self.inventory[old_material] = self.inventory[old_material].saturating_add(1);
    }
}

#[derive(Clone, Copy)]
#[repr(u32)]
enum Reward {
    Mend = 1,
    Heart,
    Power,
    Stride,
    Guard,
    Haste,
}

struct Relics {
    attack: f32,
    speed: f32,
    guard: f32,
    haste: f32,
}

struct RunRandom(u64);

impl RunRandom {
    fn shuffle<T>(&mut self, values: &mut [T]) {
        for last in (1..values.len()).rev() {
            values.swap(last, self.index(last + 1));
        }
    }

    fn index(&mut self, count: usize) -> usize {
        // SplitMix64 spreads nearby run seeds across different encounter rolls.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) % count as u64) as usize
    }
}

fn inside(position: Point, pillars: &[Point; 2]) -> bool {
    (37.0..=WIDTH - 37.0).contains(&position.0)
        && (51.0..=HEIGHT - 45.0).contains(&position.1)
        && pillars
            .iter()
            .all(|pillar| position.offset(*pillar).length() > 43.0)
}

fn move_actor(mut position: Point, direction: Point, step: f32, pillars: &[Point; 2]) -> Point {
    let horizontal = position.travel(Point(direction.0, 0.0), step);
    if inside(horizontal, pillars) {
        position = horizontal;
    }
    let vertical = position.travel(Point(0.0, direction.1), step);
    if inside(vertical, pillars) {
        position = vertical;
    }
    position
}

thread_local! {
    static RUN: RefCell<Game> = RefCell::new(Game::new());
}

#[unsafe(no_mangle)]
pub extern "C" fn restart() {
    RUN.with_borrow_mut(|game| *game = Game::new());
}

#[unsafe(no_mangle)]
pub extern "C" fn restart_seeded(seed: u32, boon: u32) {
    RUN.with_borrow_mut(|game| *game = Game::seeded(seed, boon));
}

#[unsafe(no_mangle)]
pub extern "C" fn tick(dt: f32, move_x: f32, move_y: f32, aim_x: f32, aim_y: f32) {
    RUN.with_borrow_mut(|game| {
        game.update(
            dt.clamp(0.0, 0.034),
            Point(move_x, move_y),
            Point(aim_x, aim_y),
        )
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn set_ranged(ranged: u32) {
    RUN.with_borrow_mut(|game| game.ranged = ranged != 0);
}

#[unsafe(no_mangle)]
pub extern "C" fn equip(slot: usize, material: usize) {
    RUN.with_borrow_mut(|game| game.equip(slot, material));
}

#[unsafe(no_mangle)]
pub extern "C" fn reward_option(index: usize) -> u32 {
    RUN.with_borrow(|game| game.reward_option(index))
}

#[unsafe(no_mangle)]
pub extern "C" fn choose_reward(index: usize) {
    RUN.with_borrow_mut(|game| game.choose_reward(index));
}

#[unsafe(no_mangle)]
pub extern "C" fn value(field: u32) -> f32 {
    RUN.with_borrow(|game| match field {
        0 => game.room as f32,
        1 => game.player.0,
        2 => game.player.1,
        3 => game.health,
        4 => game.aim.0,
        5 => game.aim.1,
        6 => game.strike,
        7 => f32::from(game.state),
        8 => game.ranged as u8 as f32,
        9 => game.enemies.len() as f32,
        10 => game.shots.len() as f32,
        11 => game.loot.len() as f32,
        12 => game.invulnerable,
        13 => ROOM_COUNT as f32,
        14 => game.layout as f32,
        15 => game.max_health,
        16 => game.dash.cooldown(),
        17 => f32::from(u8::from(game.reward_pending)),
        18 => game.defeated as f32,
        19 => f32::from(u8::from(game.dash.active())),
        20 => game.hostile_shots.len() as f32,
        _ => 0.0,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn material(slot: usize, inventory: u32) -> u32 {
    RUN.with_borrow(|game| {
        if inventory != 0 {
            game.inventory[slot].into()
        } else {
            game.parts[slot] as u32
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn entity(group: u32, index: usize, field: u32) -> f32 {
    RUN.with_borrow(|game| match group {
        0 => {
            let enemy = game.enemies[index];
            match field {
                0 => enemy.position.0,
                1 => enemy.position.1,
                2 => enemy.kind.into(),
                3 => enemy.windup,
                4 => enemy.target.0,
                5 => enemy.target.1,
                7 => enemy.attack.into(),
                8 => f32::from(u8::from(enemy.second_phase())),
                _ => enemy.health,
            }
        }
        1 => {
            let shot = &game.shots[index];
            [
                shot.position.0,
                shot.position.1,
                shot.direction.0,
                shot.direction.1,
            ][field as usize]
        }
        2 => {
            let (position, material) = game.loot[index];
            [position.0, position.1, material as f32][field as usize]
        }
        4 => game.hostile_shots[index].value(field),
        _ => {
            let pillar = PILLARS[game.layout][index];
            [pillar.0, pillar.1][field as usize]
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_and_aims_independently() {
        let mut game = Game::new();
        game.ranged = true;
        game.update(0.03, Point(0.0, 1.0), Point(1.0, 0.0));
        assert!(game.player.1 > START.1);
        assert!(game.shots[0].position.0 > game.player.0);
    }

    #[test]
    fn collects_and_equips_only_after_combat() {
        let mut game = Game::new();
        game.player = game.loot[0].0;
        game.update(0.01, Point::default(), Point::default());
        game.equip(0, 1);
        assert_eq!(game.parts[0], 0);
        game.enemies.clear();
        game.equip(0, 1);
        assert_eq!(game.parts[0], 1);
        assert_eq!(game.inventory[1], 0);
    }

    #[test]
    fn gate_waits_for_a_reward_and_final_boss_ends_the_run() {
        let mut game = Game::new();
        game.enemies.clear();
        game.player = Point(940.0, 300.0);
        game.update(0.01, Point::default(), Point::default());
        assert_eq!(game.room, 0);
        assert_ne!(game.reward_option(0), 0);
        game.choose_reward(3);
        assert_ne!(game.reward_option(0), 0);
        game.choose_reward(0);
        assert_eq!(game.reward_option(0), 0);
        game.update(0.01, Point::default(), Point::default());
        assert_eq!(game.room, 0);
        game.update(0.06, Point(-1.0, 0.0), Point::default());
        game.update(0.02, Point(1.0, 0.0), Point::default());
        assert_eq!(game.room, 1);
        game.enter(3);
        assert_eq!(game.enemies[0].kind, 2);
        game.enemies[0].health = 0.0;
        game.update(0.01, Point::default(), Point::default());
        assert_eq!(game.state, 0);
        assert_ne!(game.reward_option(0), 0);
        game.enter(6);
        assert_eq!(game.enemies[0].kind, 3);
        game.enemies[0].health = 0.0;
        game.update(0.01, Point::default(), Point::default());
        assert_eq!(game.state, 2);
        assert_eq!(game.reward_option(0), 0);
    }

    #[test]
    fn seed_repeats_a_full_run_of_distinct_chambers() {
        fn clear_run(seed: u32) -> Vec<(f32, f32, f32, [u32; 3])> {
            restart_seeded(seed, 0);
            assert_eq!(value(13), 7.0);
            let mut route = Vec::new();
            for room in 0..7 {
                assert_eq!(value(0), room as f32);
                let chamber = (value(14), entity(0, 0, 0), entity(0, 0, 1));
                RUN.with_borrow_mut(|game| {
                    for enemy in &mut game.enemies {
                        enemy.health = 0.0;
                    }
                    game.player = Point(928.0, 300.0);
                });
                tick(0.01, 0.0, 0.0, 0.0, 0.0);
                let rewards = [reward_option(0), reward_option(1), reward_option(2)];
                route.push((chamber.0, chamber.1, chamber.2, rewards));
                if room != 6 {
                    choose_reward(0);
                    tick(0.01, 1.0, 0.0, 0.0, 0.0);
                }
            }
            assert_eq!(value(7), 2.0);
            assert_eq!(value(18), 18.0);
            route
        }

        let route = clear_run(2048);
        for (index, chamber) in route.iter().enumerate() {
            assert!(
                route[..index]
                    .iter()
                    .all(|previous| previous.0 != chamber.0)
            );
        }
        assert_eq!(clear_run(2048), route);
        assert_ne!(clear_run(61803), route);
    }

    #[test]
    fn reward_pauses_movement_and_heals_once() {
        restart_seeded(47, 1);
        assert_eq!(value(15), 120.0);
        assert_eq!(reward_option(0), 0);
        RUN.with_borrow_mut(|game| {
            game.health = 100.0;
            game.enemies.clear();
        });
        tick(0.01, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(value(17), 1.0);
        assert_eq!(reward_option(0), 1);
        assert_ne!(reward_option(1), reward_option(2));
        tick(0.034, 1.0, 0.0, 1.0, 0.0);
        assert_eq!(value(1), START.0);
        assert_eq!(value(6), 0.0);
        choose_reward(0);
        assert_eq!(value(3), 120.0);
        RUN.with_borrow_mut(|game| game.health = 100.0);
        choose_reward(0);
        assert_eq!(value(3), 100.0);
        assert_eq!(value(17), 0.0);
    }

    #[test]
    fn seed_varies_the_mix_of_enemy_types() {
        let ranged_counts: Vec<_> = (0..8)
            .map(|seed| {
                restart_seeded(seed, 0);
                RUN.with_borrow_mut(|game| {
                    game.enemies.clear();
                    game.player = Point(928.0, 300.0);
                });
                tick(0.01, 0.0, 0.0, 0.0, 0.0);
                choose_reward(0);
                tick(0.01, 1.0, 0.0, 0.0, 0.0);
                assert_eq!(value(0), 1.0);
                assert_eq!(value(9), 3.0);
                let kinds = [entity(0, 0, 2), entity(0, 1, 2), entity(0, 2, 2)];
                assert!(kinds.contains(&0.0));
                kinds.iter().filter(|&&kind| kind == 1.0).count()
            })
            .collect();
        assert!(ranged_counts.contains(&1));
        assert!(ranged_counts.contains(&2));
    }
}
