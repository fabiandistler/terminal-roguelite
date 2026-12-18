---
language: python
target: http-service
created: 2026-12-18
---

# Terminal Roguelite

## Goal

Build an original single-player, real-time action roguelite for a Linux/macOS terminal and iPhone Safari. The player moves a golem through a short sequence of rooms viewed from above at a slight angle in the browser, aiming independently of movement and switching between melee and ranged attacks. Found materials and enemy drops can replace the golem's body parts, changing how it moves, attacks and withstands damage. A run ends when the player defeats the room boss or the golem breaks. Both interfaces use the same Python simulation.

## Users

The player can launch `uv run terminal-roguelite` in a terminal and use WASD to move, arrow keys to aim and attack, Q to switch attack mode, and the on-screen keys to swap materials and restart. In the browser, the player opens a public HTTPS URL in iPhone Safari and uses two independent touch controls for movement and aiming, with separate controls for attack mode and material swaps. The aiming control attacks while held past its dead zone, using the selected mode. The browser also supports the terminal's movement and aiming keys.

## Non-goals

- Accounts, multiplayer, saved runs, unlocks between runs and external content services.
- Levels, artwork, characters or audio taken from another game.
- In-app TLS termination, authentication and horizontal scaling. The hosting platform handles HTTPS.

## Assumptions

User decisions, preserved verbatim:

- “Also ich möchte das auf jeden Fall Echtzeit haben Vom Look und 4 so ein bisschen wie die klassischen Roadlight Spiele wie Isaac oder Ja Sachen die man so von schräg oben spielt quasi”
- “Über einen Internet-Link, auch unterwegs.”
- “Ein kurzer Run mit mehreren Räumen, Materialbeute, Umbau des Golems und einem Endgegner. Einzelspieler, ohne Konten oder Multiplayer.”
- “Für v1 reicht ein frischer Start. Materialien und Gegner sind im Spiel enthalten, ohne externe Dienste.”
- “Ich steuere Bewegung und Angriffsrichtung separat, auch per Touch.”

- “Ich will aber dass es sowohl Nahkampf als auch Fernkampfangriffe beim Golem gibt Ich bin mir aber noch nicht sicher ob wir das an Upgrades koppeln oder Materialien die man findet oder die man freischaltet Mal gucken”

Implementation defaults for review:

- Use a fixed-step simulation. Run one independent game per active browser connection. Use a same-origin WebSocket for state and input. A disconnected run ends. Serve original browser visuals from the application.
- Start with a clay body, and make earth, iron and wood available during a run. Iron improves protection at the cost of speed. Wood favors movement over protection. Earth favors durability. Clay is the baseline. A torso changes protection and health, legs change movement, and arms change strikes. The player can inspect each trade-off before a swap. Swapping never restores lost health.
- Both modes are available from the beginning of a run for v1. Melee is a short arc, and ranged attacks are directional projectiles. Each has a distinct range, cadence and visual cue. Whether future materials, upgrades or unlocks grant attack modes remains an open design question. Arm materials can tune attack attributes in v1.
- Use three rooms, including the boss room. Include two regular enemy behaviors and a boss with a telegraphed attack. Include at least one material find and one enemy drop on a seeded reference route. The player can swap parts after a room is cleared. Combat continues in real time even when the player stands still.
- Use a restrained terminal palette and symbols to distinguish enemies, pickups, doors and the player. Use original angled surfaces, distinct material colors and visible attack cues in the browser. Controls, health and material effects remain visible on a phone.

## Definition of Done

- Smoke command: `docker rm -f app-smoke >/dev/null 2>&1; docker build -t app:test . && docker run --rm -d -p 8000:8000 --name app-smoke app:test && curl -sf --retry 10 --retry-all-errors --retry-delay 1 localhost:8000/health; rc=$?; docker rm -f app-smoke >/dev/null 2>&1; exit $rc`
- Required artifact: multi-stage Dockerfile whose `test` target runs the suite, and an HTTP `/health` endpoint.
- Non-goal: TLS, auth, horizontal scaling inside the application.
- Automated checks cover idle-time enemy movement, independent movement and aiming, different melee and ranged behavior, loot and the effects of body-part changes, room transitions, victory, defeat and restart. The terminal starts in a PTY and restores it on exit. The web service serves the browser client and isolates concurrent runs.
- Play a full run in a terminal and on an iPhone via Safari, including aiming while moving, switching between melee and ranged attacks, collecting and equipping material, reaching the boss, and restarting. Verify the public HTTPS link and WebSocket from outside the host network. Record the deployment URL and device result once hosting is available.
