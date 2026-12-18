use super::Point;

const CAPACITY: [f32; 4] = [12.0, 25.0, 15.0, 21.0];
const ARMOR: [f32; 4] = [1.0, 2.0, 1.0, 2.0];
const STRIKE: [f32; 4] = [2.0, 4.0, 2.0, 3.0];
const SPEED: [f32; 4] = [7.0, 5.0, 12.0, 6.0];
const LAYER_LIMIT: usize = 3;
const IRON: usize = 1;
const FRAGMENT_LIFETIME: f32 = 0.8;

pub(super) struct Golem {
    plates: [Vec<Plate>; 3],
    next_hit_slot: usize,
    fragments: Vec<Fragment>,
}

impl Golem {
    pub(super) fn new() -> Self {
        let mut golem = Self::bare();
        for slot in 0..golem.plates.len() {
            golem.reinforce(slot, 0);
        }
        golem
    }

    pub(super) fn bare() -> Self {
        Self {
            plates: std::array::from_fn(|_| Vec::new()),
            next_hit_slot: 1,
            fragments: Vec::new(),
        }
    }

    pub(super) fn reinforce(&mut self, slot: usize, material: usize) -> bool {
        let Some(layers) = self.plates.get_mut(slot) else {
            return false;
        };
        let Some(&health) = CAPACITY.get(material) else {
            return false;
        };
        if layers.len() == LAYER_LIMIT {
            return false;
        }
        layers.push(Plate { material, health });
        true
    }

    pub(super) fn absorb(
        &mut self,
        damage: f32,
        position: Point,
        facing: Point,
    ) -> (f32, Option<(Point, usize)>) {
        let slot_count = self.plates.len();
        let Some(slot) = (0..slot_count)
            .map(|offset| (self.next_hit_slot + offset) % slot_count)
            .find(|&slot| !self.plates[slot].is_empty())
        else {
            return (damage, None);
        };
        self.next_hit_slot = (slot + 1) % slot_count;
        let layers = &mut self.plates[slot];
        let outermost = layers.last_mut().expect("selected slot has a plate");
        if outermost.health > damage {
            outermost.health -= damage;
            return (0.0, None);
        }
        let overflow = damage - outermost.health;
        let material = outermost.material;
        layers.pop();
        let sideways = Point(-facing.1, facing.0);
        let direction = match slot {
            0 => facing.travel(sideways, -0.5).unit(),
            1 => sideways,
            _ => sideways.travel(facing, -0.8).unit(),
        };
        let position = position.travel(direction, 20.0);
        self.fragments.push(Fragment {
            position,
            direction,
            material,
            slot,
            age: 0.0,
        });
        (overflow, Some((position, material)))
    }

    pub(super) fn advance_fragments(&mut self, dt: f32) {
        self.fragments.retain_mut(|fragment| {
            fragment.age += dt;
            let speed = 155.0 * (1.0 - fragment.age / FRAGMENT_LIFETIME).max(0.0);
            fragment.position = fragment.position.travel(fragment.direction, speed * dt);
            fragment.age < FRAGMENT_LIFETIME
        });
    }

    pub(super) fn clear_fragments(&mut self) {
        self.fragments.clear();
    }

    pub(super) fn plate_count(&self, slot: usize) -> usize {
        self.plates.get(slot).map_or(0, Vec::len)
    }

    pub(super) fn plate(&self, slot: usize, layer: usize, field: u32) -> f32 {
        self.plates
            .get(slot)
            .and_then(|plates| plates.get(layer))
            .map_or(0.0, |plate| match field {
                0 => plate.material as f32,
                1 => plate.health,
                2 => CAPACITY[plate.material],
                _ => 0.0,
            })
    }

    pub(super) fn shell_health(&self) -> f32 {
        self.plates.iter().flatten().map(|plate| plate.health).sum()
    }

    pub(super) fn shell_capacity(&self) -> f32 {
        self.plates
            .iter()
            .flatten()
            .map(|plate| CAPACITY[plate.material])
            .sum()
    }

    pub(super) fn scale(&self) -> f32 {
        1.0 + self.size() * 0.06
    }

    pub(super) fn fragment_count(&self) -> usize {
        self.fragments.len()
    }

    pub(super) fn fragment(&self, index: usize, field: u32) -> f32 {
        self.fragments
            .get(index)
            .map_or(0.0, |fragment| match field {
                0 => fragment.position.0,
                1 => fragment.position.1,
                2 => fragment.material as f32,
                3 => fragment.age,
                4 => fragment.slot as f32,
                _ => 0.0,
            })
    }

    pub(super) fn armor_bonus(&self) -> f32 {
        self.slot_bonus(0, &ARMOR)
    }

    pub(super) fn strike_bonus(&self) -> f32 {
        self.slot_bonus(1, &STRIKE)
    }

    pub(super) fn blade_reach(&self) -> f32 {
        self.plate_count(1) as f32 * 7.0
    }

    pub(super) fn speed_bonus(&self) -> f32 {
        self.slot_bonus(2, &SPEED)
    }

    pub(super) fn has_iron_legs(&self) -> bool {
        self.plates[2].iter().any(|plate| plate.material == IRON)
    }

    pub(super) fn ram_bonus(&self) -> f32 {
        self.size() * 1.5
    }

    fn size(&self) -> f32 {
        self.plates.iter().map(Vec::len).sum::<usize>() as f32
    }

    fn slot_bonus(&self, slot: usize, values: &[f32; 4]) -> f32 {
        self.plates[slot]
            .iter()
            .map(|plate| values[plate.material])
            .sum()
    }
}

struct Plate {
    material: usize,
    health: f32,
}

struct Fragment {
    position: Point,
    direction: Point,
    material: usize,
    slot: usize,
    age: f32,
}
