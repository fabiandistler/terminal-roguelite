"""Seeded rooms, inventory and real-time run progression."""

from dataclasses import asdict
from random import Random

from terminal_roguelite.combat import (
    advance_enemies,
    advance_player_attacks,
    move_player,
)
from terminal_roguelite.model import (
    HEIGHT,
    MATERIALS,
    WIDTH,
    Controls,
    Enemy,
    Pickup,
    Pillar,
    Room,
    RunState,
    Slot,
    Vector,
    body_stats,
)


def new_run(seed: int) -> RunState:
    rng = Random(seed)  # noqa: S311 - room layouts must be reproducible.
    rooms = [
        Room(
            "The Kiln",
            [
                _enemy(rng, "crawler", 13, 5, "wood"),
                _enemy(rng, "crawler", 17, 9, "earth"),
            ],
            [Pickup(Vector(4, 7), "iron")],
            (Pillar(Vector(9, 3)), Pillar(Vector(17, 11))),
        ),
        Room(
            "Root Vault",
            [
                _enemy(rng, "skitter", 13, 3, "wood"),
                _enemy(rng, "crawler", 17, 7, "iron"),
                _enemy(rng, "skitter", 12, 11, "earth"),
            ],
            [Pickup(Vector(8, 2), "earth")],
            (Pillar(Vector(8, 4)), Pillar(Vector(15, 11)), Pillar(Vector(18, 3))),
        ),
        Room(
            "The Hollow Crown",
            [Enemy("warden", Vector(17, 7), 142, "iron", cooldown=2.2)],
            [],
            (Pillar(Vector(10, 3)), Pillar(Vector(10, 11))),
        ),
    ]
    return RunState(seed, rooms)


def step_run(run: RunState, controls: Controls) -> None:
    if run.status != "playing":
        if controls.restart:
            _restart(run)
        return
    if controls.mode is not None:
        run.mode = controls.mode
    if controls.equip is not None:
        equip_material(run, *controls.equip)
    stats = body_stats(run.body)
    move_player(run, controls.move, stats)
    advance_player_attacks(run, controls, stats)
    advance_enemies(run, stats)
    collect_materials(run)
    advance_rooms(run)


def equip_material(run: RunState, slot: Slot, material: str) -> bool:
    if run.room.enemies or run.status != "playing":
        return False
    previous = run.body.material(slot)
    if material == previous or run.inventory.get(material, 0) <= 0:
        return False
    run.inventory[material] -= 1
    run.inventory[previous] = run.inventory.get(previous, 0) + 1
    setattr(run.body, slot, material)
    run.health = min(run.health, body_stats(run.body).max_health)
    return True


def collect_materials(run: RunState) -> None:
    for enemy in run.room.enemies:
        if enemy.hp <= 0:
            run.room.pickups.append(Pickup(enemy.position, enemy.drop))
    run.room.enemies = [enemy for enemy in run.room.enemies if enemy.hp > 0]
    remaining = []
    for pickup in run.room.pickups:
        if (pickup.position - run.position).length() < 0.8:
            run.inventory[pickup.material] = run.inventory.get(pickup.material, 0) + 1
        else:
            remaining.append(pickup)
    run.room.pickups = remaining


def advance_rooms(run: RunState) -> None:
    if run.health <= 0:
        run.status = "defeat"
    elif not run.room.enemies:
        if run.room_index == len(run.rooms) - 1:
            run.status = "victory"
        elif run.position.x >= WIDTH - 1 and abs(run.position.y - HEIGHT / 2) <= 1.15:
            run.room_index += 1
            run.position = Vector(2, HEIGHT / 2)
            run.projectiles.clear()
            run.strike = None


def view_run(run: RunState) -> dict:
    room = run.room
    return {
        "size": [WIDTH, HEIGHT],
        "room": room.name,
        "room_index": run.room_index + 1,
        "room_count": len(run.rooms),
        "status": run.status,
        "player": _xy(run.position),
        "aim": _xy(run.aim),
        "hurt": run.hurt,
        "mode": run.mode,
        "health": run.health,
        "stats": asdict(body_stats(run.body)),
        "parts": asdict(run.body),
        "materials": {name: asdict(material) for name, material in MATERIALS.items()},
        "inventory": {
            name: count for name, count in run.inventory.items() if count > 0
        },
        "clear": not room.enemies,
        "enemies": [
            {
                "kind": enemy.kind,
                "position": _xy(enemy.position),
                "hp": enemy.hp,
                "windup": enemy.windup,
                "target": _xy(enemy.target),
            }
            for enemy in room.enemies
        ],
        "pickups": [
            {"position": _xy(pickup.position), "material": pickup.material}
            for pickup in room.pickups
        ],
        "pillars": [_xy(pillar.position) for pillar in room.pillars],
        "projectiles": [_xy(shot.position) for shot in run.projectiles],
        "strike": None
        if run.strike is None
        else {"origin": _xy(run.strike.origin), "direction": _xy(run.strike.direction)},
    }


def _enemy(rng: Random, kind: str, x: float, y: float, drop: str) -> Enemy:
    hp = 21 if kind == "skitter" else 32
    return Enemy(
        kind, Vector(x + rng.uniform(-0.7, 0.7), y + rng.uniform(-0.7, 0.7)), hp, drop
    )


def _restart(run: RunState) -> None:
    run.__dict__.update(vars(new_run(run.seed)))


def _xy(point: Vector) -> list[float]:
    return [point.x, point.y]
