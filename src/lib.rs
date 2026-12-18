use std::cell::RefCell;

mod chambers;
mod combat;
mod golem;

const WIDTH: f32 = 1000.0;
const HEIGHT: f32 = 600.0;
const START: Point = Point(105.0, 300.0);
const ROOM_COUNT: usize = chambers::LAYOUT_COUNT;
const MID_WARDEN: usize = 4;
const CROWN_WARDEN: usize = ROOM_COUNT - 1;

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
    knockback: Point,
    hit_by_dash: bool,
    rammed: bool,
    stagger: f32,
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
            knockback: Point::default(),
            hit_by_dash: false,
            rammed: false,
            stagger: 0.0,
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
    bounced: bool,
}

struct Game {
    room: usize,
    layout: usize,
    layouts: [usize; ROOM_COUNT],
    pillars: Vec<Point>,
    random: RunRandom,
    player: Point,
    velocity: Point,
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
    golem: golem::Golem,
    enemies: Vec<Enemy>,
    defeated: u32,
    shots: Vec<Shot>,
    hostile_shots: Vec<combat::HostileShot>,
    combat_events: Vec<combat::CombatEvent>,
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
            pillars: Vec::new(),
            random,
            player: START,
            velocity: Point::default(),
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
            golem: golem::Golem::new(),
            enemies: Vec::new(),
            defeated: 0,
            shots: Vec::new(),
            hostile_shots: Vec::new(),
            combat_events: Vec::new(),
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
        self.pillars = chambers::pillars(self.layout, &mut self.random);
        self.player = START;
        self.velocity = Point::default();
        self.invulnerable = 0.0;
        self.cooldown = 0.0;
        self.strike = 0.0;
        self.dash = combat::Dash::default();
        self.shots.clear();
        self.hostile_shots.clear();
        self.golem.clear_fragments();
        self.reward_pending = false;
        self.rewards = if room == CROWN_WARDEN {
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
            MID_WARDEN => vec![Enemy::new(chambers::warden_position(&mut self.random), 2)],
            CROWN_WARDEN => vec![Enemy::new(chambers::warden_position(&mut self.random), 3)],
            _ => {
                let enemy_count = [2, 3, 3, 4, 0, 4, 4, 5, 0][room];
                let melee_count = 1 + self.random.index(enemy_count - 1);
                chambers::enemy_positions(&self.pillars, enemy_count, room == 0, &mut self.random)
                    .into_iter()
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
        self.combat_events.clear();
        if self.state != 0 || self.reward_pending {
            return;
        }
        let was_at_exit = self.at_exit();
        self.golem.advance_fragments(dt);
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
            if self.room == CROWN_WARDEN {
                self.state = 2;
            } else if self.rewards.is_some() {
                self.reward_pending = true;
                self.velocity = Point::default();
                self.dash = combat::Dash::default();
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

    fn reinforce(&mut self, slot: usize, material: usize) {
        if self.state != 0 || !self.enemies.is_empty() {
            return;
        }
        if let Some(stock) = self.inventory.get_mut(material)
            && *stock > 0
            && self.golem.reinforce(slot, material)
        {
            *stock -= 1;
        }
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

fn inside(position: Point, pillars: &[Point]) -> bool {
    inside_bounds(position) && !pillar_blocks(position, pillars)
}

fn inside_bounds(position: Point) -> bool {
    (37.0..=WIDTH - 37.0).contains(&position.0) && (51.0..=HEIGHT - 45.0).contains(&position.1)
}

fn pillar_blocks(position: Point, pillars: &[Point]) -> bool {
    pillars
        .iter()
        .any(|pillar| position.offset(*pillar).length() <= combat::PILLAR_RADIUS)
}

fn move_actor(position: Point, direction: Point, step: f32, pillars: &[Point]) -> Point {
    move_actor_with_contact(position, direction, step, pillars).0
}

fn move_actor_with_contact(
    mut position: Point,
    direction: Point,
    step: f32,
    pillars: &[Point],
) -> (Point, bool) {
    let mut pillar_contact = false;
    for axis in [Point(direction.0, 0.0), Point(0.0, direction.1)] {
        let candidate = position.travel(axis, step);
        if inside_bounds(candidate) {
            if pillar_blocks(candidate, pillars) {
                pillar_contact = true;
            } else {
                position = candidate;
            }
        }
    }
    (position, pillar_contact)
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
pub extern "C" fn reinforce(slot: usize, material: usize) {
    RUN.with_borrow_mut(|game| game.reinforce(slot, material));
}

#[unsafe(no_mangle)]
pub extern "C" fn plate_count(slot: usize) -> usize {
    RUN.with_borrow(|game| game.golem.plate_count(slot))
}

#[unsafe(no_mangle)]
pub extern "C" fn plate(slot: usize, layer: usize, field: u32) -> f32 {
    RUN.with_borrow(|game| game.golem.plate(slot, layer, field))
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
        21 => game.pillars.len() as f32,
        22 => game.golem.shell_health(),
        23 => game.golem.shell_capacity(),
        24 => game.golem.scale(),
        25 => game.golem.fragment_count() as f32,
        26 => game.golem.armor_bonus(),
        27 => game.golem.strike_bonus(),
        28 => game.golem.speed_bonus(),
        29 => game.golem.ram_bonus(),
        30 => game.combat_events.len() as f32,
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
                9 => enemy.knockback.length(),
                10 => enemy.stagger,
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
        5 => game.golem.fragment(index, field),
        6 => game.combat_events[index].value(field),
        _ => {
            let pillar = game.pillars[index];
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
    fn a_forge_plate_consumes_salvage_and_grows_the_golem() {
        restart();
        RUN.with_borrow_mut(|game| game.inventory[1] = 4);
        let starting_scale = value(24);
        let starting_strike = value(27);
        reinforce(1, 1);
        assert_eq!(plate_count(1), 1);
        assert_eq!(material(1, 1), 4);

        RUN.with_borrow_mut(|game| game.enemies.clear());
        reinforce(1, 1);
        assert_eq!(material(1, 1), 3);
        assert_eq!(plate_count(1), 2);
        assert_eq!(plate(1, 1, 0), 1.0);
        assert_eq!(plate(1, 1, 1), 25.0);
        assert_eq!(value(27), starting_strike + 4.0);
        assert!(value(24) > starting_scale);

        reinforce(1, 1);
        reinforce(1, 1);
        reinforce(3, 1);
        reinforce(1, 5);
        assert_eq!(plate_count(1), 3);
        assert_eq!(material(1, 1), 2);
    }

    #[test]
    fn a_warden_attack_breaks_off_the_outer_arm_and_weakens_the_golem() {
        restart();
        RUN.with_borrow_mut(|game| {
            game.inventory[1] = 1;
            game.enemies.clear();
        });
        reinforce(1, 1);
        let before = value(24);
        RUN.with_borrow_mut(|game| {
            game.pillars.clear();
            let mut warden = Enemy::new(Point(270.0, 300.0), 2);
            warden.cooldown = 0.0;
            game.enemies.push(warden);
        });

        for _ in 0..44 {
            tick(0.02, 0.0, 0.0, 0.0, 0.0);
        }
        assert_eq!(plate_count(1), 1);
        assert_eq!(value(27), 2.0);
        assert!(value(24) < before);
        assert_eq!(value(3), 96.0);
        assert_eq!(value(25), 1.0);
        assert_eq!(entity(5, 0, 2), 1.0);
        assert_eq!(entity(5, 0, 4), 1.0);
        let fragment_y = entity(5, 0, 1);
        tick(0.02, 0.0, 0.0, 0.0, 0.0);
        assert!(entity(5, 0, 1) > fragment_y);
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
        for _ in 0..8 {
            game.update(0.02, Point(-1.0, 0.0), Point::default());
        }
        assert!(!game.at_exit());
        for _ in 0..20 {
            game.update(0.02, Point(1.0, 0.0), Point::default());
        }
        assert_eq!(game.room, 1);
        game.enter(MID_WARDEN);
        assert_eq!(game.enemies[0].kind, 2);
        game.enemies[0].health = 0.0;
        game.update(0.01, Point::default(), Point::default());
        assert_eq!(game.state, 0);
        assert_ne!(game.reward_option(0), 0);
        game.enter(CROWN_WARDEN);
        assert_eq!(game.enemies[0].kind, 3);
        game.enemies[0].health = 0.0;
        game.update(0.01, Point::default(), Point::default());
        assert_eq!(game.state, 2);
        assert_eq!(game.reward_option(0), 0);
    }

    #[test]
    fn seed_repeats_a_full_run_of_distinct_chambers() {
        #[derive(Debug, PartialEq)]
        struct ChamberSnapshot {
            layout: u32,
            pillars: Vec<(f32, f32)>,
            enemies: Vec<(f32, f32, f32)>,
            rewards: [u32; 3],
        }

        fn clear_run(seed: u32) -> Vec<ChamberSnapshot> {
            restart_seeded(seed, 0);
            assert_eq!(value(13), 9.0);
            let mut route = Vec::new();
            for room in 0..ROOM_COUNT {
                assert_eq!(value(0), room as f32);
                let pillars = (0..value(21) as usize)
                    .map(|index| (entity(3, index, 0), entity(3, index, 1)))
                    .collect();
                let enemies = (0..value(9) as usize)
                    .map(|index| {
                        (
                            entity(0, index, 0),
                            entity(0, index, 1),
                            entity(0, index, 2),
                        )
                    })
                    .collect();
                RUN.with_borrow_mut(|game| {
                    for enemy in &mut game.enemies {
                        enemy.health = 0.0;
                    }
                    game.player = Point(928.0, 300.0);
                });
                tick(0.01, 0.0, 0.0, 0.0, 0.0);
                route.push(ChamberSnapshot {
                    layout: value(14) as u32,
                    pillars,
                    enemies,
                    rewards: [reward_option(0), reward_option(1), reward_option(2)],
                });
                if room != CROWN_WARDEN {
                    choose_reward(0);
                    walk_through_exit(room);
                }
            }
            assert_eq!(value(7), 2.0);
            assert_eq!(value(18), 27.0);
            route
        }

        let route = clear_run(2048);
        for (index, chamber) in route.iter().enumerate() {
            assert!(
                route[..index]
                    .iter()
                    .all(|previous| previous.layout != chamber.layout)
            );
        }
        assert_eq!(clear_run(2048), route);
        let other_route = clear_run(61803);
        assert!(route.iter().any(|chamber| {
            other_route
                .iter()
                .any(|other| other.layout == chamber.layout && other.pillars != chamber.pillars)
        }));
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
                walk_through_exit(0);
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

    #[test]
    fn generated_chambers_keep_entrances_spawns_and_exits_clear() {
        let layouts = [2, 3, 3, 4, 1, 4, 4, 5, 1];
        for seed in 0..64 {
            let mut game = Game::seeded(seed, 0);
            for (room, enemy_count) in layouts.into_iter().enumerate() {
                game.enter(room);
                assert_eq!(game.enemies.len(), enemy_count);
                assert!(inside(START, &game.pillars));
                assert!(inside(Point(940.0, 300.0), &game.pillars));
                assert!(
                    game.enemies
                        .iter()
                        .all(|enemy| inside(enemy.position, &game.pillars))
                );
                for (index, pillar) in game.pillars.iter().enumerate() {
                    assert!(
                        game.pillars[..index]
                            .iter()
                            .all(|other| pillar.offset(*other).length()
                                > 2.0 * combat::PILLAR_RADIUS)
                    );
                }
            }
        }
    }

    fn walk_through_exit(room: usize) {
        for _ in 0..10 {
            tick(0.02, 1.0, 0.0, 0.0, 0.0);
            if value(0) as usize != room {
                return;
            }
        }
        panic!("open east gate did not advance to the next chamber");
    }
}
