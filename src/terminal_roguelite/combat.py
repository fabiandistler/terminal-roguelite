"""Movement, enemy behavior and attacks for a fixed simulation tick."""

from math import sqrt

from terminal_roguelite.model import (
    DT,
    HEIGHT,
    WIDTH,
    Controls,
    Enemy,
    Projectile,
    Room,
    RunState,
    Stats,
    Strike,
    Vector,
)

MELEE_RANGE = 2.45
PROJECTILE_SPEED = 17
BOSS_RADIUS = 2.5


def move_player(run: RunState, move: Vector, stats: Stats) -> None:
    run.position = _move(run.room, run.position, move.unit() * (stats.speed * DT))


def advance_player_attacks(run: RunState, controls: Controls, stats: Stats) -> None:
    run.cooldown = max(0, run.cooldown - DT)
    if run.strike is not None:
        run.strike.life -= DT
        if run.strike.life <= 0:
            run.strike = None
    if controls.aim.length():
        run.aim = controls.aim.unit()
        if run.cooldown == 0:
            _attack(run, stats)
    run.projectiles = [
        shot for shot in run.projectiles if _advance_projectile(run, shot)
    ]


def advance_enemies(run: RunState, stats: Stats) -> None:
    run.hurt = max(0, run.hurt - DT)
    for enemy in run.room.enemies:
        if enemy.hp <= 0:
            continue
        if enemy.kind == "warden":
            _advance_warden(run, enemy, stats)
        else:
            _advance_regular(run, enemy, stats)


def _attack(run: RunState, stats: Stats) -> None:
    if run.mode == "ranged":
        run.cooldown = 0.38 * stats.cadence
        run.projectiles.append(Projectile(run.position, run.aim, 9 + stats.damage))
        return
    run.cooldown = 0.48 * stats.cadence
    run.strike = Strike(run.position, run.aim)
    for enemy in run.room.enemies:
        offset = enemy.position - run.position
        if offset.length() <= MELEE_RANGE and (
            not offset.length() or offset.unit().dot(run.aim) >= 0.48
        ):
            enemy.hp -= 18 + stats.damage


def _advance_projectile(run: RunState, shot: Projectile) -> bool:
    shot.life -= DT
    shot.position += shot.direction * (PROJECTILE_SPEED * DT)
    if shot.life <= 0 or not _inside(run.room, shot.position, 0.08):
        return False
    for enemy in run.room.enemies:
        radius = 0.85 if enemy.kind == "warden" else 0.48
        if enemy.hp > 0 and (enemy.position - shot.position).length() <= radius:
            enemy.hp -= shot.damage
            return False
    return True


def _advance_regular(run: RunState, enemy: Enemy, stats: Stats) -> None:
    offset = run.position - enemy.position
    distance = offset.length()
    enemy.cooldown -= DT
    if distance > 0.78:
        speed = 3.9 if enemy.kind == "skitter" else 2.4
        weave = (
            Vector(-offset.y, offset.x).unit() * 0.22
            if enemy.kind == "skitter"
            else Vector()
        )
        direction = _pursuit_direction(run.room, enemy.position, offset + weave)
        enemy.position = _move(run.room, enemy.position, direction * (speed * DT))
    elif enemy.cooldown <= 0:
        _hurt(run, 10 if enemy.kind == "skitter" else 17, stats)
        enemy.cooldown = 0.8


def _advance_warden(run: RunState, enemy: Enemy, stats: Stats) -> None:
    enemy.cooldown -= DT
    if enemy.windup > 0:
        enemy.windup = max(0, enemy.windup - DT)
        if enemy.windup == 0:
            if (run.position - enemy.target).length() <= BOSS_RADIUS:
                _hurt(run, 34, stats)
            enemy.cooldown = 1.15
        return
    offset = run.position - enemy.position
    if enemy.cooldown <= 0:
        enemy.target = run.position
        enemy.windup = 0.65
    elif offset.length() > 1.25:
        direction = _pursuit_direction(run.room, enemy.position, offset)
        enemy.position = _move(run.room, enemy.position, direction * (2.1 * DT))


def _pursuit_direction(room: Room, origin: Vector, offset: Vector) -> Vector:
    direction = offset.unit()
    obstacles = sorted(
        room.pillars, key=lambda pillar: (pillar.position - origin).length()
    )
    for pillar in obstacles:
        center = pillar.position - origin
        projection = center.dot(direction)
        clearance = pillar.radius + 0.49
        if not 0 < projection < offset.length():
            continue
        if (center - direction * projection).length() >= clearance:
            continue
        bearing = center.unit()
        tangent = Vector(-bearing.y, bearing.x)
        side = 1 if direction.dot(tangent) >= 0 else -1
        sine = min(1.0, clearance / center.length())
        return bearing * sqrt(1 - sine * sine) + tangent * (side * sine)
    return direction


def _hurt(run: RunState, damage: int, stats: Stats) -> None:
    if run.hurt == 0:
        run.health = max(0, run.health - max(1, damage - stats.armor))
        run.hurt = 0.36


def _inside(room: Room, point: Vector, radius: float) -> bool:
    return (
        radius <= point.x <= WIDTH - radius
        and radius <= point.y <= HEIGHT - radius
        and all(
            (point - pillar.position).length() >= pillar.radius + radius
            for pillar in room.pillars
        )
    )


def _move(room: Room, point: Vector, movement: Vector) -> Vector:
    sideways = Vector(point.x + movement.x, point.y)
    vertical = Vector(point.x, point.y + movement.y)
    if _inside(room, sideways + Vector(0, movement.y), 0.36):
        return point + movement
    if _inside(room, sideways, 0.36):
        return sideways
    if _inside(room, vertical, 0.36):
        return vertical
    return point
