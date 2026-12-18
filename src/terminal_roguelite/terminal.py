"""Real-time terminal client with independent movement and aim."""

import argparse
import curses
from dataclasses import dataclass, field
from secrets import randbits
from time import monotonic, sleep

from terminal_roguelite.game import new_run, step_run
from terminal_roguelite.model import (
    DT,
    HEIGHT,
    SLOTS,
    WIDTH,
    Controls,
    RunState,
    Vector,
    body_stats,
)

MOVE = {ord("a"): (-1, 0), ord("d"): (1, 0), ord("w"): (0, -1), ord("s"): (0, 1)}
AIM = {
    curses.KEY_LEFT: (-1, 0),
    curses.KEY_RIGHT: (1, 0),
    curses.KEY_UP: (0, -1),
    curses.KEY_DOWN: (0, 1),
}
HOLD_SECONDS = 0.24
ENEMIES = {"crawler": "c", "skitter": "s", "warden": "W"}
MATERIAL_ICONS = {"earth": "e", "iron": "i", "wood": "w", "clay": "o"}


@dataclass
class TerminalKeys:
    held: dict[int, float] = field(default_factory=dict)
    slot: int = 0
    material: int = 0

    def controls(self, keys: list[int], now: float, run: RunState) -> Controls:
        pressed = {key for key in keys if self.held.get(key, 0) <= now}
        self.held = {key: expiry for key, expiry in self.held.items() if expiry > now}
        self.held.update(dict.fromkeys(keys, now + HOLD_SECONDS))
        if ord("j") in pressed:
            self.slot = (self.slot + 1) % len(SLOTS)
        if ord("k") in pressed:
            self.material += 1
        material = self.selected_material(run)
        equip = (
            (SLOTS[self.slot], material) if material and ord("e") in pressed else None
        )
        mode = (
            ("ranged" if run.mode == "melee" else "melee")
            if ord("q") in pressed
            else None
        )
        return Controls(
            self.axis(MOVE), self.axis(AIM), mode, equip, ord("r") in pressed
        )

    def axis(self, directions: dict[int, tuple[int, int]]) -> Vector:
        active = [directions[key] for key in self.held if key in directions]
        return Vector(sum(x for x, _ in active), sum(y for _, y in active)).unit()

    def selected_material(self, run: RunState) -> str | None:
        available = sorted(name for name, count in run.inventory.items() if count > 0)
        return available[self.material % len(available)] if available else None


def main() -> None:
    parser = argparse.ArgumentParser(description="Play Hollow Crown in the terminal.")
    parser.add_argument("--seed", type=int, help="Reuse a room layout.")
    options = parser.parse_args()
    curses.wrapper(_play, options.seed if options.seed is not None else randbits(32))


def render_terminal(run: RunState, keys: TerminalKeys) -> list[str]:
    grid = [[" " for _ in range(WIDTH * 2)] for _ in range(HEIGHT)]

    def draw(point: Vector, glyph: str) -> None:
        x = min(WIDTH * 2 - 1, max(0, int(point.x * 2)))
        y = min(HEIGHT - 1, max(0, int(point.y)))
        grid[y][x] = glyph

    for pillar in run.room.pillars:
        draw(pillar.position, "#")
    for pickup in run.room.pickups:
        draw(pickup.position, MATERIAL_ICONS[pickup.material])
    for shot in run.projectiles:
        draw(shot.position, "*")
    if run.strike is not None:
        draw(run.strike.origin + run.strike.direction * 1.5, "/")
    for enemy in run.room.enemies:
        if enemy.windup:
            draw(enemy.target, "!")
        draw(enemy.position, ENEMIES[enemy.kind])
    if not run.room.enemies:
        draw(Vector(WIDTH - 0.3, HEIGHT / 2), ">")
    draw(run.position, "@")
    return _terminal_lines(run, keys, grid)


def _terminal_lines(
    run: RunState, keys: TerminalKeys, grid: list[list[str]]
) -> list[str]:
    stats = body_stats(run.body)
    border = "+" + "-" * (WIDTH * 2) + "+"
    status = {
        "playing": "Room clear. Exit east."
        if not run.room.enemies
        else "Fight through the chamber.",
        "victory": "Crown shattered. R: restart.",
        "defeat": "Golem shattered. R: restart.",
    }[run.status]
    available = " ".join(
        f"{name} x{count}" for name, count in run.inventory.items() if count > 0
    )
    return [
        f"HOLLOW CROWN / {run.room.name.upper()} / {run.room_index + 1}/{len(run.rooms)}",
        f"HP {run.health}/{stats.max_health}   ARMOR {stats.armor}   {run.mode.upper()}",
        border,
        *["|" + "".join(row) + "|" for row in grid],
        border,
        f"Torso {run.body.torso} | Arms {run.body.arms} | Legs {run.body.legs}",
        f"Bag: {available or 'empty'}",
        f"J/K select: {SLOTS[keys.slot]} + {keys.selected_material(run) or '-'} | E equip when clear",
        "WASD move | Arrows aim/attack | Q mode | X exit",
        status,
    ]


def _play(screen: curses.window, seed: int) -> None:
    screen.nodelay(True)
    screen.keypad(True)
    run = new_run(seed)
    keys = TerminalKeys()
    deadline = monotonic()
    while True:
        pressed = _read_keys(screen)
        if ord("x") in pressed or 27 in pressed:
            return
        step_run(run, keys.controls(pressed, monotonic(), run))
        _draw(screen, render_terminal(run, keys))
        deadline = max(deadline + DT, monotonic())
        sleep(max(0, deadline - monotonic()))


def _read_keys(screen: curses.window) -> list[int]:
    pressed = []
    for _ in range(64):
        key = screen.getch()
        if key == -1:
            break
        pressed.append(key)
    return pressed


def _draw(screen: curses.window, lines: list[str]) -> None:
    height, width = screen.getmaxyx()
    screen.erase()
    if height < len(lines) or width <= WIDTH * 2 + 2:
        lines = ["Resize to at least 51 columns x 23 rows. X exits."]
    for row, line in enumerate(lines[:height]):
        screen.addnstr(row, 0, line, max(0, width - 1))
    screen.refresh()
