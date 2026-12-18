use super::*;

const DASH_DURATION: f32 = 0.15;
const DASH_RECOVERY: f32 = 0.58;
const DASH_SPEED: f32 = 800.0;
pub(super) const PILLAR_RADIUS: f32 = 43.0;

#[derive(Default)]
pub(super) struct Dash {
    direction: Point,
    remaining: f32,
    recovery: f32,
    recharge_duration: f32,
}

impl Dash {
    pub(super) fn cooldown(&self) -> f32 {
        if self.recovery > 0.0 {
            self.recovery / self.recharge_duration
        } else {
            0.0
        }
    }

    pub(super) fn active(&self) -> bool {
        self.remaining > 0.0
    }
}

pub(super) struct HostileShot {
    position: Point,
    direction: Point,
    life: f32,
    speed: f32,
    damage: f32,
}

impl HostileShot {
    pub(super) fn value(&self, field: u32) -> f32 {
        match field {
            0 => self.position.0,
            1 => self.position.1,
            2 => self.direction.0,
            3 => self.direction.1,
            _ => 0.0,
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dodge(move_x: f32, move_y: f32) {
    RUN.with_borrow_mut(|game| game.begin_dodge(Point(move_x, move_y)));
}

impl Game {
    pub(super) fn advance_movement(&mut self, dt: f32, movement: Point) {
        let dodge_time = dt.min(self.dash.remaining);
        if dodge_time > 0.0 {
            let origin = self.player;
            self.player = move_actor(
                self.player,
                self.dash.direction,
                DASH_SPEED * dodge_time,
                &self.pillars,
            );
            self.bash_enemies(origin);
        }
        let walk_time = dt - dodge_time;
        if walk_time > 0.0 {
            let speed = [233.0, 189.0, 286.0, 213.0][self.parts[2]]
                + self.relics.speed
                + self.golem.speed_bonus();
            let input = movement.unit();
            let desired = Point::default().travel(input, speed);
            let handling = if input.length() > 0.0 { 26.0 } else { 18.0 };
            self.velocity = self.velocity.travel(
                desired.offset(self.velocity),
                1.0 - (-handling * walk_time).exp(),
            );
            self.player =
                move_with_velocity(self.player, &mut self.velocity, walk_time, &self.pillars);
        }
        self.dash.remaining = (self.dash.remaining - dt).max(0.0);
        self.dash.recovery = (self.dash.recovery - dt).max(0.0);
    }

    pub(super) fn attack(&mut self) {
        if self.dash.active() {
            return;
        }
        let cadence = [1.0, 1.13, 0.79, 1.04][self.parts[1]];
        self.cooldown = cadence * self.relics.haste * if self.ranged { 0.25 } else { 0.37 };
        if self.ranged {
            let mut shot = Shot {
                position: self.player,
                direction: self.aim,
                life: 0.78,
                bounced: false,
            };
            if shot.advance(23.0, &self.pillars) {
                self.shots.push(shot);
            }
        } else {
            self.strike = 0.17;
            let reach = 112.0 + self.golem.blade_reach();
            let damage = 23.0
                + [0.0, 8.0, -3.0, 5.0][self.parts[1]]
                + self.relics.attack
                + self.golem.strike_bonus();
            for enemy in &mut self.enemies {
                let delta = enemy.position.offset(self.player);
                let heading = delta.unit();
                if delta.length() < reach && self.aim.0 * heading.0 + self.aim.1 * heading.1 > 0.42
                {
                    enemy.take_hit(heading, damage, 450.0);
                }
            }
        }
    }

    pub(super) fn advance_shots(&mut self, dt: f32) {
        let damage = 11.0
            + [0.0, 4.0, -2.0, 3.0][self.parts[1]]
            + (self.relics.attack + self.golem.strike_bonus()) * 0.5;
        for shot in &mut self.shots {
            shot.life -= dt;
            if shot.life <= 0.0 || !shot.advance(570.0 * dt, &self.pillars) {
                shot.life = 0.0;
                continue;
            }
            for enemy in &mut self.enemies {
                let radius = if enemy.kind >= 2 { 38.0 } else { 25.0 };
                if enemy.health > 0.0 && enemy.position.offset(shot.position).length() < radius {
                    enemy.take_hit(shot.direction, damage, 145.0);
                    shot.life = 0.0;
                    break;
                }
            }
        }
        self.shots.retain(|shot| shot.life > 0.0);
    }

    pub(super) fn advance_enemies(&mut self, dt: f32) {
        let pillars = &self.pillars;
        let mut damage: f32 = 0.0;
        for enemy in self.enemies.iter_mut().filter(|enemy| enemy.health > 0.0) {
            damage = damage.max(enemy.advance(dt, self.player, pillars, &mut self.hostile_shots));
        }
        self.receive_damage(damage);
    }

    pub(super) fn advance_hostile_shots(&mut self, dt: f32) {
        let pillars = &self.pillars;
        let vulnerable = !self.dash.active() && self.invulnerable == 0.0;
        let mut damage: f32 = 0.0;
        self.hostile_shots.retain_mut(|shot| {
            shot.life -= dt;
            shot.position = shot.position.travel(shot.direction, shot.speed * dt);
            if shot.life <= 0.0 || !inside(shot.position, pillars) {
                return false;
            }
            if vulnerable && shot.position.offset(self.player).length() < 19.0 {
                damage = damage.max(shot.damage);
                return false;
            }
            true
        });
        self.receive_damage(damage);
    }

    fn begin_dodge(&mut self, movement: Point) {
        if self.state != 0 || self.reward_pending || self.dash.recovery > 0.0 {
            return;
        }
        let direction = if movement.length() > 0.1 {
            movement.unit()
        } else {
            self.aim
        };
        let recovery = DASH_RECOVERY * self.dash_recharge;
        self.velocity = Point::default();
        for enemy in &mut self.enemies {
            enemy.hit_by_dash = false;
        }
        self.dash = Dash {
            direction,
            remaining: DASH_DURATION,
            recovery,
            recharge_duration: recovery,
        };
    }

    fn bash_enemies(&mut self, origin: Point) {
        let path = self.player.offset(origin);
        let length = path.length();
        if length == 0.0 {
            return;
        }
        let heading = path.unit();
        let damage = 12.0 + self.golem.ram_bonus();
        for enemy in self
            .enemies
            .iter_mut()
            .filter(|enemy| enemy.health > 0.0 && !enemy.hit_by_dash)
        {
            let delta = enemy.position.offset(origin);
            let projected = delta.0 * heading.0 + delta.1 * heading.1;
            let nearest = origin.travel(heading, projected.clamp(0.0, length));
            let reach = if enemy.kind >= 2 { 50.0 } else { 39.0 };
            if enemy.position.offset(nearest).length() < reach {
                enemy.hit_by_dash = true;
                enemy.take_hit(heading, damage, 560.0);
                if enemy.kind < 2 {
                    enemy.windup = 0.0;
                    enemy.attack = 0;
                }
            }
        }
    }

    fn receive_damage(&mut self, damage: f32) {
        if damage > 0.0 && !self.dash.active() && self.invulnerable == 0.0 {
            let armor = [0.0, 5.0, -2.0, 3.0][self.parts[0]] + self.golem.armor_bonus();
            let damage = (damage - armor - self.relics.guard).max(1.0);
            let overflow = self.golem.absorb(damage, self.player, self.aim);
            self.health = (self.health - overflow).max(0.0);
            self.invulnerable = 0.43;
        }
    }
}

impl Shot {
    fn advance(&mut self, mut distance: f32, pillars: &[Point]) -> bool {
        while let Some((contact, pillar)) = self.first_pillar_hit(distance, pillars) {
            if self.bounced {
                return false;
            }
            self.bounced = true;
            self.position = self.position.travel(self.direction, contact);
            let normal = self.position.offset(pillar).unit();
            let approach = self.direction.0 * normal.0 + self.direction.1 * normal.1;
            self.direction = self.direction.travel(normal, -2.0 * approach).unit();
            self.position = self.position.travel(normal, 0.01);
            distance -= contact;
        }
        self.position = self.position.travel(self.direction, distance);
        inside(self.position, pillars)
    }

    fn first_pillar_hit(&self, distance: f32, pillars: &[Point]) -> Option<(f32, Point)> {
        pillars
            .iter()
            .filter_map(|&pillar| {
                let delta = pillar.offset(self.position);
                let along = delta.0 * self.direction.0 + delta.1 * self.direction.1;
                let across = delta.0 * self.direction.1 - delta.1 * self.direction.0;
                let half_chord_squared = PILLAR_RADIUS.powi(2) - across.powi(2);
                if half_chord_squared <= 0.0 {
                    return None;
                }
                let contact = along - half_chord_squared.sqrt();
                (0.0..=distance)
                    .contains(&contact)
                    .then_some((contact, pillar))
            })
            .min_by(|left, right| left.0.total_cmp(&right.0))
    }
}

const MELEE_SWING: u8 = 1;
const AIMED_SHOT: u8 = 2;
const GROUND_SLAM: u8 = 3;
const SHOT_FAN: u8 = 4;
const TWIN_SLAM: u8 = 5;
const WIDE_SHOT_FAN: u8 = 6;

impl Enemy {
    pub(super) fn second_phase(&self) -> bool {
        match self.kind {
            2 => self.health <= 77.5,
            3 => self.health <= 115.0,
            _ => false,
        }
    }

    fn advance(
        &mut self,
        dt: f32,
        player: Point,
        pillars: &[Point],
        shots: &mut Vec<HostileShot>,
    ) -> f32 {
        self.cooldown -= dt;
        let recoiling = self.knockback.length() > 75.0;
        self.position = move_with_velocity(self.position, &mut self.knockback, dt, pillars);
        self.knockback = Point::default().travel(self.knockback, (-10.0 * dt).exp());
        if self.windup > 0.0 {
            self.windup = (self.windup - dt).max(0.0);
            return if self.windup == 0.0 {
                self.release_attack(player, shots)
            } else {
                0.0
            };
        }
        if recoiling {
            return 0.0;
        }

        let delta = player.offset(self.position);
        let range = [52.0, 360.0, 620.0, 660.0][usize::from(self.kind)];
        if self.cooldown <= 0.0 && delta.length() < range {
            self.begin_attack(player);
        } else {
            self.advance_position(dt, delta, pillars);
        }
        0.0
    }

    fn begin_attack(&mut self, player: Point) {
        let alternating = self.attack_count.rem_euclid(2) == 0;
        let (attack, windup, recovery) = match (self.kind, self.second_phase()) {
            (0, _) => (MELEE_SWING, 0.32, 0.56),
            (1, _) => (AIMED_SHOT, 0.55, 0.90),
            (2, false) => (GROUND_SLAM, 0.80, 1.15),
            (2, true) if alternating => (SHOT_FAN, 0.60, 0.83),
            (2, true) => (GROUND_SLAM, 0.63, 0.83),
            (3, false) if alternating => (SHOT_FAN, 0.68, 0.94),
            (3, true) if alternating => (WIDE_SHOT_FAN, 0.68, 0.94),
            (3, true) => (TWIN_SLAM, 0.57, 0.75),
            _ => (TWIN_SLAM, 0.77, 1.0),
        };
        self.attack = attack;
        self.windup = windup;
        self.cooldown = windup + recovery;
        self.target = player;
        self.attack_count += 1;
    }

    fn release_attack(&mut self, player: Point, shots: &mut Vec<HostileShot>) -> f32 {
        let attack = std::mem::take(&mut self.attack);
        let target_distance = player.offset(self.target).length();
        match attack {
            MELEE_SWING if target_distance < 61.0 => 18.0,
            GROUND_SLAM if target_distance < 100.0 => 30.0,
            TWIN_SLAM
                if target_distance < 84.0 || player.offset(self.position).length() < 106.0 =>
            {
                35.0
            }
            AIMED_SHOT => {
                self.fire_shots(&[0.0], 350.0, 13.0, shots);
                0.0
            }
            SHOT_FAN => {
                self.fire_shots(&[-0.50, -0.25, 0.0, 0.25, 0.50], 375.0, 19.0, shots);
                0.0
            }
            WIDE_SHOT_FAN => {
                self.fire_shots(
                    &[-0.74, -0.49, -0.24, 0.0, 0.24, 0.49, 0.74],
                    375.0,
                    19.0,
                    shots,
                );
                0.0
            }
            _ => 0.0,
        }
    }

    fn fire_shots(&self, angles: &[f32], speed: f32, damage: f32, shots: &mut Vec<HostileShot>) {
        let heading = self.target.offset(self.position).unit();
        let heading = if heading.length() > 0.0 {
            heading
        } else {
            Point(-1.0, 0.0)
        };
        shots.extend(angles.iter().map(|angle| {
            let (sin, cos) = angle.sin_cos();
            let direction = Point(
                heading.0 * cos - heading.1 * sin,
                heading.0 * sin + heading.1 * cos,
            );
            HostileShot {
                position: self.position,
                direction,
                life: 1.85,
                speed,
                damage,
            }
        }));
    }

    fn advance_position(&mut self, dt: f32, delta: Point, pillars: &[Point]) {
        let distance = delta.length();
        let heading = delta.unit();
        let heading = match self.kind {
            0 if distance <= 43.0 => return,
            1 if distance < 165.0 => Point(-heading.0, -heading.1),
            1 if distance <= 292.0 => return,
            2 | 3 if distance <= 75.0 => return,
            _ => heading,
        };
        let heading = self.avoid_pillars(heading, pillars);
        let step = [106.0, 112.0, 89.0, 97.0][usize::from(self.kind)] * dt;
        let next = move_actor(self.position, heading, step, pillars);
        self.position = if next.offset(self.position).length() < step * 0.1 {
            move_actor(self.position, Point(-heading.1, heading.0), step, pillars)
        } else {
            next
        };
    }

    fn avoid_pillars(&self, heading: Point, pillars: &[Point]) -> Point {
        let sideways = Point(-heading.1, heading.0);
        let obstruction = pillars
            .iter()
            .filter_map(|pillar| {
                let delta = pillar.offset(self.position);
                let forward = delta.0 * heading.0 + delta.1 * heading.1;
                let across = delta.0 * sideways.0 + delta.1 * sideways.1;
                ((0.0..75.0).contains(&forward) && across.abs() < 51.0).then_some((forward, across))
            })
            .min_by(|left, right| left.0.total_cmp(&right.0));

        match obstruction {
            Some((_, across)) => {
                let side = if across > 0.0 { -1.0 } else { 1.0 };
                let preferred = heading.travel(sideways, side * 1.8).unit();
                if inside(self.position.travel(preferred, 8.0), pillars) {
                    preferred
                } else {
                    heading.travel(sideways, -side * 1.8).unit()
                }
            }
            None => heading,
        }
    }

    fn take_hit(&mut self, direction: Point, damage: f32, impulse: f32) {
        let mobility = [1.0, 1.0, 0.24, 0.16][usize::from(self.kind)];
        self.health -= damage;
        self.knockback = Point::default().travel(direction, impulse * mobility);
    }
}

fn move_with_velocity(position: Point, velocity: &mut Point, dt: f32, pillars: &[Point]) -> Point {
    if dt == 0.0 {
        return position;
    }
    let next = move_actor(position, *velocity, dt, pillars);
    if next.0 == position.0 {
        velocity.0 = 0.0;
    }
    if next.1 == position.1 {
        velocity.1 = 0.0;
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dodge_moves_in_the_chosen_direction_and_has_a_recovery_period() {
        restart();
        let start = value(1);
        dodge(1.0, 0.0);
        tick(0.03, -1.0, 0.0, 0.0, 0.0);
        assert!(value(1) > start + 15.0);
        tick_for(0.20);
        assert_eq!(value(19), 0.0);
        assert!(value(16) > 0.0);
        dodge(-1.0, 0.0);
        assert_eq!(value(19), 0.0);
        tick_for(0.60);
        dodge(-1.0, 0.0);
        assert_eq!(value(19), 1.0);
    }

    #[test]
    fn dash_bashes_an_enemy_once_and_sends_it_sliding() {
        encounter(0, 38.0, Point(225.0, 100.0));
        dodge(1.0, 0.0);
        tick_for(0.06);
        assert_eq!(entity(0, 0, 6), 26.0);

        tick_for(0.09);
        assert_eq!(entity(0, 0, 6), 26.0);
        assert!(entity(0, 0, 0) > 335.0);
    }

    #[test]
    fn a_blade_hit_pushes_a_light_enemy_further_than_a_boss() {
        encounter(0, 38.0, Point(225.0, 100.0));
        tick(0.01, 0.0, 0.0, 1.0, 0.0);
        tick_for(0.10);
        let light_enemy_position = entity(0, 0, 0);

        encounter(3, 230.0, Point(225.0, 100.0));
        tick(0.01, 0.0, 0.0, 1.0, 0.0);
        tick_for(0.10);
        let boss_position = entity(0, 0, 0);
        assert!(boss_position > 302.0);
        assert!(light_enemy_position > boss_position + 15.0);
    }

    #[test]
    fn an_iron_arm_extends_blade_reach_and_adds_damage() {
        encounter(0, 38.0, Point(185.0, 100.0));
        tick(0.01, 0.0, 0.0, 1.0, 0.0);
        assert_eq!(entity(0, 0, 6), 38.0);

        encounter(0, 38.0, Point(185.0, 100.0));
        RUN.with_borrow_mut(|game| assert!(game.golem.reinforce(1, 1)));
        tick(0.01, 0.0, 0.0, 1.0, 0.0);
        assert_eq!(entity(0, 0, 6), 11.0);
    }

    #[test]
    fn a_bolt_has_less_push_than_a_blade() {
        encounter(0, 38.0, Point(225.0, 100.0));
        tick(0.01, 0.0, 0.0, 1.0, 0.0);
        tick_for(0.10);
        let blade_position = entity(0, 0, 0);

        encounter(0, 38.0, Point(225.0, 100.0));
        set_ranged(1);
        tick(0.01, 0.0, 0.0, 1.0, 0.0);
        tick_for(0.10);
        let bolt_position = entity(0, 0, 0);
        assert_eq!(entity(0, 0, 6), 27.0);
        assert!(bolt_position > 302.0);
        assert!(blade_position > bolt_position + 12.0);
    }

    #[test]
    fn a_bolt_reflects_off_a_pillar_and_hits_an_enemy_behind_the_player() {
        encounter(0, 38.0, Point(200.0, 100.0));
        RUN.with_borrow_mut(|game| {
            game.enemies[0].position = Point(100.0, 100.0);
            game.pillars.push(Point(280.0, 100.0));
        });
        set_ranged(1);
        tick(0.01, 0.0, 0.0, 1.0, 0.0);
        tick_for(0.04);
        assert_eq!(value(10), 1.0);
        assert!(entity(1, 0, 2) < -0.99);
        tick_for(0.20);
        assert_eq!(entity(0, 0, 6), 27.0);
    }

    #[test]
    fn a_glancing_bolt_uses_the_pillar_normal_and_expires_at_the_next_pillar() {
        encounter(0, 38.0, Point(200.0, 130.0));
        RUN.with_borrow_mut(|game| {
            game.pillars
                .extend([Point(280.0, 160.0), Point(245.0, 52.0)]);
        });
        set_ranged(1);
        tick(0.01, 0.0, 0.0, 1.0, 0.0);
        tick_for(0.04);
        assert_eq!(value(10), 1.0);
        assert!(entity(1, 0, 3) < -0.9);
        tick_for(0.06);
        assert_eq!(value(10), 0.0);
    }

    #[test]
    fn releasing_movement_keeps_a_brief_momentum() {
        restart();
        tick(0.03, 0.0, 1.0, 0.0, 0.0);
        let position_at_release = value(2);
        tick_for(0.10);
        assert!(value(2) > position_at_release + 2.0);
        let position_after_braking = value(2);
        tick_for(0.60);
        assert!(value(2) < position_after_braking + 2.0);
    }

    #[test]
    fn pursuing_enemy_steers_around_a_pillar() {
        encounter(0, 38.0, Point(220.0, 300.0));
        RUN.with_borrow_mut(|game| {
            game.enemies[0].position = Point(570.0, 300.0);
            game.pillars.push(Point(450.0, 300.0));
        });

        tick_for(3.0);
        assert!(entity(0, 0, 0) < 410.0);
    }

    #[test]
    fn a_dodge_avoids_a_slam_even_when_a_wall_stops_the_player() {
        encounter(2, 155.0, Point(37.0, 100.0));
        tick_for(0.82);
        assert_eq!(value(3), 70.0);

        encounter(2, 155.0, Point(37.0, 100.0));
        tick_for(0.75);
        dodge(-1.0, 0.0);
        tick_for(0.07);
        assert_eq!(value(1), 37.0);
        assert_eq!(value(3), 100.0);
    }

    #[test]
    fn ranged_enemy_telegraphs_its_aim_then_fires_toward_the_mark() {
        encounter(1, 21.0, Point(90.0, 100.0));
        tick_for(0.01);
        assert_eq!(entity(0, 0, 7), 2.0);
        assert_eq!(entity(0, 0, 4), 90.0);
        assert_eq!(value(20), 0.0);
        tick(0.03, 0.0, 1.0, 0.0, 0.0);
        assert_eq!(entity(0, 0, 5), 100.0);
        tick_for(0.55);
        assert_eq!(value(20), 1.0);
        assert_eq!(entity(4, 0, 2), -1.0);
    }

    #[test]
    fn wounded_final_boss_fires_a_wider_fan() {
        encounter(3, 230.0, Point(90.0, 100.0));
        tick_for(0.70);
        assert_eq!(entity(0, 0, 8), 0.0);
        assert_eq!(value(20), 5.0);

        encounter(3, 110.0, Point(90.0, 100.0));
        tick_for(0.01);
        assert_eq!(entity(0, 0, 8), 1.0);
        assert_eq!(entity(0, 0, 7), 6.0);
        tick_for(0.69);
        assert_eq!(value(20), 7.0);
    }

    #[test]
    fn a_phase_change_preserves_the_announced_fan() {
        encounter(3, 125.0, Point(225.0, 100.0));
        tick_for(0.01);
        assert_eq!(entity(0, 0, 7), 4.0);
        assert_eq!(entity(0, 0, 8), 0.0);

        tick(0.01, 0.0, 0.0, 1.0, 0.0);
        assert_eq!(entity(0, 0, 8), 1.0);
        assert_eq!(entity(0, 0, 7), 4.0);

        tick_for(0.69);
        assert_eq!(value(20), 5.0);
    }

    fn encounter(kind: u8, health: f32, player: Point) {
        restart();
        RUN.with_borrow_mut(|game| {
            game.player = player;
            game.pillars.clear();
            game.golem = golem::Golem::bare();
            game.enemies = vec![Enemy {
                health,
                cooldown: 0.0,
                ..Enemy::new(Point(300.0, 100.0), kind)
            }];
        });
    }

    fn tick_for(seconds: f32) {
        for _ in 0..(seconds / 0.01).round() as usize {
            tick(0.01, 0.0, 0.0, 0.0, 0.0);
        }
    }
}
