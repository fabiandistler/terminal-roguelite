# Hollow Crown

An original browser action roguelite. Scavenge parts for your golem and
survive nine chambers guarded by two Wardens. Every run rearranges cover,
varies enemy approaches, and offers a different set of relics. The Rust
simulation runs locally in WebAssembly.

## Play

With stable Rust installed through rustup:

```sh
rustup target add wasm32-unknown-unknown
cargo run --locked
```

Open [the game](http://127.0.0.1:8000).

- Move with WASD. Hold arrow keys to aim and attack, or click and hold in the
  arena. Press Q to switch between Blade and Bolt, Space to dash, or Escape
  to pause.
- On a touch screen, use the left stick to move and the right stick to aim
  and attack. Tap the buttons to switch weapons or dash.
- Ram enemies with the dash to knock them back and interrupt smaller foes.
  Blade strikes send enemies sliding. Bolts can ricochet once off stone
  pillars, so an angled shot can reach an enemy behind cover.
- Pick a reward after clearing a chamber. Salvage glowing fragments and take
  them to the Field Forge before leaving through the east gate. Reforge a
  base part or spend one fragment to add a plate, up to three per body part.
  Torso plates improve armor, arm plates add damage and reach, and leg
  plates add speed. Every plate makes the golem bigger and its ram stronger.
- Plates absorb hits before they reach the core. A broken plate falls away
  and takes its bonus with it. Rebuild that layer when the forge opens again.
- Finish a run to earn Embers. Spend them on starting boons for future
  runs. Embers, boons and records are saved in the current browser.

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
node --test web/legacy.test.mjs
```
