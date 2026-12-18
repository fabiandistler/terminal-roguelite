# Hollow Crown

An original real-time roguelite for the terminal and browser. Guide a clay
golem through three rooms, rebuild it with what you find, and defeat the Warden.

## Play

Install [uv](https://docs.astral.sh/uv/) and run:

```sh
uv sync --locked
uv run terminal-roguelite
uv run terminal-roguelite-web
```

Open [the game on your computer](http://127.0.0.1:8000) for the web version.
On an iPhone, use the left stick to move and the right stick to aim and attack.
Switch between melee and ranged using the buttons in the middle. Both modes are
available from the start. In the terminal or with a browser keyboard, use WASD
to move, arrow keys to aim and attack, and Q to switch mode. In the terminal,
use J/K to choose a body part and material, E to equip, R to restart after a
run, and X to leave. Terminal input depends on key repeat, so terminals that
only repeat the last held key may require alternating movement and aim.

Walk over materials to collect them. Once a room is clear, equip a material
in the workshop. The torso affects armor and maximum health, arms affect
attack damage and cadence, and legs affect speed. The east gate opens after
combat. Use `--seed 8` with the terminal command to repeat one layout.

## Deploy

Build the container and run it behind a hosting platform or HTTPS reverse proxy
that forwards the original Host header and scheme and supports WebSocket upgrades
on `/play`. Set `FORWARDED_ALLOW_IPS` to the trusted proxy addresses if the proxy
connects from outside loopback. Give the player the resulting public HTTPS URL. The process defaults
to port 8000 and accepts a platform-supplied `PORT`. Set `/health` as the health
check. Closing the page ends the run.

```sh
docker build -t hollow-crown .
docker run --rm -p 8000:8000 hollow-crown
```

Use a host with a deployment account already set up. Run through an entire game
from an iPhone in Safari over mobile data before sharing the URL.

## Checks

`bash ci.sh` runs the tests, lint, formatting and Python type checks.
