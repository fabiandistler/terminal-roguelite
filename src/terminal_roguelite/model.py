"""Game state and material rules shared by both interfaces."""

from dataclasses import dataclass, field
from math import hypot
from typing import Literal

HZ = 30
DT = 1 / HZ
WIDTH = 24
HEIGHT = 14
SLOTS = ("torso", "arms", "legs")
Slot = Literal["torso", "arms", "legs"]
Mode = Literal["melee", "ranged"]


@dataclass(frozen=True)
class Vector:
    x: float = 0
    y: float = 0

    def __add__(self, other: "Vector") -> "Vector":
        return Vector(self.x + other.x, self.y + other.y)

    def __sub__(self, other: "Vector") -> "Vector":
        return Vector(self.x - other.x, self.y - other.y)

    def __mul__(self, scale: float) -> "Vector":
        return Vector(self.x * scale, self.y * scale)

    def length(self) -> float:
        return hypot(self.x, self.y)

    def unit(self) -> "Vector":
        length = self.length()
        return self * (1 / length) if length else self

    def dot(self, other: "Vector") -> float:
        return self.x * other.x + self.y * other.y


@dataclass(frozen=True)
class Material:
    health: int
    armor: int
    damage: int
    speed: float
    cadence: float
    color: str


MATERIALS = {
    "clay": Material(100, 1, 0, 5.2, 1.0, "#c58365"),
    "earth": Material(128, 2, 1, 4.7, 1.05, "#c7a263"),
    "iron": Material(113, 6, 4, 4.1, 1.18, "#a2bace"),
    "wood": Material(88, 0, -1, 6.4, 0.80, "#a5b678"),
}


@dataclass
class Body:
    torso: str = "clay"
    arms: str = "clay"
    legs: str = "clay"

    def material(self, slot: Slot) -> str:
        return getattr(self, slot)


@dataclass(frozen=True)
class Stats:
    max_health: int
    armor: int
    damage: int
    speed: float
    cadence: float


def body_stats(parts: Body) -> Stats:
    torso = MATERIALS[parts.torso]
    arms = MATERIALS[parts.arms]
    legs = MATERIALS[parts.legs]
    return Stats(torso.health, torso.armor, arms.damage, legs.speed, arms.cadence)


@dataclass(frozen=True)
class Controls:
    move: Vector = Vector()
    aim: Vector = Vector()
    mode: Mode | None = None
    equip: tuple[Slot, str] | None = None
    restart: bool = False


@dataclass
class Enemy:
    kind: str
    position: Vector
    hp: int
    drop: str
    cooldown: float = 0.5
    windup: float = 0
    target: Vector = Vector()


@dataclass
class Projectile:
    position: Vector
    direction: Vector
    damage: int
    life: float = 0.62


@dataclass
class Strike:
    origin: Vector
    direction: Vector
    life: float = 0.15


@dataclass(frozen=True)
class Pickup:
    position: Vector
    material: str


@dataclass(frozen=True)
class Pillar:
    position: Vector
    radius: float = 0.66


@dataclass
class Room:
    name: str
    enemies: list[Enemy]
    pickups: list[Pickup]
    pillars: tuple[Pillar, ...]


@dataclass
class RunState:
    seed: int
    rooms: list[Room]
    position: Vector = Vector(2, HEIGHT / 2)
    aim: Vector = Vector(1, 0)
    body: Body = field(default_factory=Body)
    inventory: dict[str, int] = field(default_factory=dict)
    health: int = 100
    room_index: int = 0
    status: Literal["playing", "victory", "defeat"] = "playing"
    mode: Mode = "melee"
    cooldown: float = 0
    hurt: float = 0
    projectiles: list[Projectile] = field(default_factory=list)
    strike: Strike | None = None

    @property
    def room(self) -> Room:
        return self.rooms[self.room_index]
