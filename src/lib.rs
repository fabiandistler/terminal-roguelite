use std::cell::RefCell;

const WIDTH: f32 = 1000.0;
const HEIGHT: f32 = 600.0;
const START: Point = Point(105.0, 300.0);
const PILLARS: [[Point; 2]; 3] = [
    [Point(390.0, 185.0), Point(630.0, 425.0)],
    [Point(375.0, 410.0), Point(650.0, 175.0)],
    [Point(340.0, 185.0), Point(340.0, 420.0)],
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
}

impl Enemy {
    fn new(position: Point, kind: u8) -> Self {
        Self {
            position,
            health: [38.0, 21.0, 155.0][usize::from(kind)],
            kind,
            windup: 0.0,
            cooldown: 1.8,
            target: position,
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
    player: Point,
    aim: Point,
    health: f32,
    invulnerable: f32,
    cooldown: f32,
    strike: f32,
    ranged: bool,
    state: u8,
    inventory: [u8; 4],
    parts: [usize; 3],
    enemies: Vec<Enemy>,
    shots: Vec<Shot>,
    loot: Vec<(Point, usize)>,
}

impl Game {
    fn new() -> Self {
        let mut game = Self {
            room: 0,
            player: START,
            aim: Point(1.0, 0.0),
            health: 100.0,
            invulnerable: 0.0,
            cooldown: 0.0,
            strike: 0.0,
            ranged: false,
            state: 0,
            inventory: [0; 4],
            parts: [0; 3],
            enemies: Vec::new(),
            shots: Vec::new(),
            loot: Vec::new(),
        };
        game.enter(0);
        game
    }

    fn enter(&mut self, room: usize) {
        self.room = room;
        self.player = START;
        self.strike = 0.0;
        self.shots.clear();
        (self.enemies, self.loot) = match room {
            0 => (
                vec![
                    Enemy::new(Point(610.0, 225.0), 0),
                    Enemy::new(Point(785.0, 400.0), 1),
                ],
                vec![(Point(205.0, 300.0), 1)],
            ),
            1 => (
                vec![
                    Enemy::new(Point(620.0, 115.0), 1),
                    Enemy::new(Point(700.0, 290.0), 0),
                    Enemy::new(Point(665.0, 483.0), 1),
                ],
                vec![(Point(200.0, 200.0), 2)],
            ),
            _ => (vec![Enemy::new(Point(735.0, 300.0), 2)], Vec::new()),
        };
    }

    fn update(&mut self, dt: f32, movement: Point, aim: Point) {
        if self.state != 0 {
            return;
        }
        let pillars = &PILLARS[self.room];
        let speed = [233.0, 189.0, 286.0, 213.0][self.parts[2]];
        self.player = move_actor(self.player, movement.unit(), speed * dt, pillars);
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
        self.enemies.retain(|enemy| {
            if enemy.health <= 0.0 {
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
            if self.room == 2 {
                self.state = 2;
            } else if self.player.0 > 929.0 && (self.player.1 - 300.0).abs() < 65.0 {
                self.enter(self.room + 1);
            }
        }
    }

    fn attack(&mut self) {
        let cadence = [1.0, 1.13, 0.79, 1.04][self.parts[1]];
        self.cooldown = cadence * if self.ranged { 0.25 } else { 0.37 };
        if self.ranged {
            self.shots.push(Shot {
                position: self.player.travel(self.aim, 23.0),
                direction: self.aim,
                life: 0.78,
            });
        } else {
            self.strike = 0.17;
            for enemy in &mut self.enemies {
                let delta = enemy.position.offset(self.player);
                let heading = delta.unit();
                if delta.length() < 112.0 && self.aim.0 * heading.0 + self.aim.1 * heading.1 > 0.42
                {
                    enemy.health -= 23.0 + [0.0, 8.0, -3.0, 5.0][self.parts[1]];
                }
            }
        }
    }

    fn advance_shots(&mut self, dt: f32) {
        for shot in &mut self.shots {
            shot.life -= dt;
            shot.position = shot.position.travel(shot.direction, 570.0 * dt);
            if !inside(shot.position, &PILLARS[self.room]) {
                shot.life = 0.0;
                continue;
            }
            for enemy in &mut self.enemies {
                let radius = if enemy.kind == 2 { 38.0 } else { 25.0 };
                if enemy.health > 0.0 && enemy.position.offset(shot.position).length() < radius {
                    enemy.health -= 11.0 + [0.0, 4.0, -2.0, 3.0][self.parts[1]];
                    shot.life = 0.0;
                    break;
                }
            }
        }
        self.shots.retain(|shot| shot.life > 0.0);
    }

    fn advance_enemies(&mut self, dt: f32) {
        for enemy in self.enemies.iter_mut().filter(|enemy| enemy.health > 0.0) {
            enemy.cooldown -= dt;
            let delta = self.player.offset(enemy.position);
            let distance = delta.length();
            let damage = if enemy.kind == 2 && enemy.windup > 0.0 {
                enemy.windup = (enemy.windup - dt).max(0.0);
                if enemy.windup == 0.0 && self.player.offset(enemy.target).length() < 101.0 {
                    32.0
                } else {
                    0.0
                }
            } else if enemy.kind == 2 && enemy.cooldown <= 0.0 {
                enemy.windup = 0.83;
                enemy.cooldown = 2.45;
                enemy.target = self.player;
                0.0
            } else if distance > 36.0 {
                let step = [91.0, 143.0, 77.0][usize::from(enemy.kind)] * dt;
                let pillars = &PILLARS[self.room];
                let heading = delta.unit();
                let next = move_actor(enemy.position, heading, step, pillars);
                enemy.position = if next.offset(enemy.position).length() < step * 0.1 {
                    move_actor(enemy.position, Point(-heading.1, heading.0), step, pillars)
                } else {
                    next
                };
                0.0
            } else if enemy.kind != 2 && enemy.cooldown <= 0.0 {
                enemy.cooldown = 0.78;
                if enemy.kind == 0 { 18.0 } else { 12.0 }
            } else {
                0.0
            };
            if damage > 0.0 && self.invulnerable == 0.0 {
                self.health =
                    (self.health - damage + [0.0, 5.0, -2.0, 3.0][self.parts[0]]).max(0.0);
                self.invulnerable = 0.43;
            }
        }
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
        _ => {
            let pillar = PILLARS[game.room][index];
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
    fn advances_through_gate_and_finishes_after_warden() {
        let mut game = Game::new();
        game.enemies.clear();
        game.player = Point(940.0, 300.0);
        game.update(0.01, Point::default(), Point::default());
        assert_eq!(game.room, 1);
        game.enter(2);
        game.enemies[0].health = 0.0;
        game.update(0.01, Point::default(), Point::default());
        assert_eq!(game.state, 2);
    }
}
