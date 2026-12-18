# Hollow Crown

An original browser action roguelite. Fight through three chambers, equip
salvaged materials and defeat the Warden. The Rust simulation runs locally
in WebAssembly. Each browser tab starts its own run.

## Play

With stable Rust installed through rustup:

```sh
rustup target add wasm32-unknown-unknown
cargo run --locked
```

Open [the game](http://127.0.0.1:8000).

- Move with WASD. Hold arrow keys to aim and attack, or click and hold in the
  arena. Press Q to switch between melee and ranged.
- On a touch screen, use the left stick to move and the right stick to aim
  and attack. Use the buttons to switch weapons.
- Walk over loot to collect it. Equip parts after clearing a room, then head
  through the gate on the east edge. Torso changes armor, arms change attack
  damage and cadence, and legs change speed.

For a phone on the same network, run `HOST=0.0.0.0 cargo run --locked` and
open the computer's LAN address on port 8000. Set `PORT` to use another port.

## Posit Workbench

Run the game server in one Workbench terminal. In a second terminal in the
same session, run:

```sh
/usr/lib/rstudio-server/bin/rserver-url -l 8000
```

Open the URL it prints in a browser tab. Keep the final slash in the URL so
the browser resolves the game assets inside the session's proxy path.

## Checks

```sh
cargo fmt --check
cargo test --locked
cargo build --release --locked
```
