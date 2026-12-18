import {loadLegacy, recordRun, purchaseBoon, boons} from './legacy.mjs';

const byId = id => document.getElementById(id);
const canvas = byId('arena');
const overlay = byId('overlay');
const outsideDialog = [canvas, ...document.querySelectorAll('.masthead, .controls, .workshop')];
const ctx = canvas.getContext('2d');
const {width, height} = canvas;
const keys = new Set();
const axes = {move: [0, 0], aim: [0, 0]};
const keyboard = new Set(['w', 'a', 's', 'd', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'q', ' ']);
const rooms = ['The Kiln', 'Cinderworks', 'Ash Passage', 'Smelter Gallery', 'The Iron Gate',
  'Root Vault', 'Basalt Halls', 'Cinder Labyrinth', 'The Hollow Crown'];
const formations = ['Crosswind', 'Broken Aisle', 'The Pocket', 'Split Lane', 'Furnace Banks',
  'Open Court', 'Switchback', 'Needle Court', 'Ruined Ring'];
const chamberLight = ['#71351a20', '#77572937', '#65374840', '#7b40253c', '#3837774a',
  '#0968453f', '#11335150', '#44244850', '#71234b50'];
const materials = ['Clay', 'Iron', 'Rootwood', 'Basalt'];
const materialColors = ['#eaac7a', '#b9dfff', '#a8ed94', '#ddabd9'];
const parts = ['Torso', 'Arms', 'Legs'];
const partEffects = [
  ['Standard guard', '5 less damage per hit', '2 more damage per hit', '3 less damage per hit'],
  ['Standard strikes', 'Stronger hits, 13% longer cooldown', 'Lighter hits, 21% shorter cooldown', 'Stronger hits, 4% longer cooldown'],
  ['Standard speed', '19% slower movement', '23% faster movement', '9% slower movement'],
];
const relics = [
  null,
  ['Mend', 'Restore 36 integrity'],
  ['Heartstone', '+15 max and current integrity'],
  ['Serrated Core', '+5 blade damage, +2.5 bolt damage'],
  ['Windstep', '+28 move speed'],
  ['Iron Ward', 'Take 3 less damage per hit'],
  ['Quickening', '12% shorter attack cooldown'],
];
const motion = matchMedia('(prefers-reduced-motion: reduce)');
let engine, atlas, backdrop;
let screen = 'launch';
let legacy = loadLegacy();
let boonId = 0;
let mouse = null;
let lastFrame = 0;
let hudKey = '';
let workshopKey = '';
let mode = 0;
let dashRequested = false;
let playerLean = 0;
let wake = [];
let wallHit = null;
let wallContact = false;

const state = {
  room: 0, x: 1, y: 2, hp: 3, aimX: 4, aimY: 5, slash: 6, end: 7,
  enemies: 9, shots: 10, loot: 11, hurt: 12, totalRooms: 13, layout: 14, maxHp: 15,
  dash: 16, reward: 17, kills: 18, dashing: 19, enemyShots: 20, pillars: 21,
};

function loadImage(path) {
  const img = new Image();
  img.src = path;
  return img.decode().then(() => img);
}

async function startClient() {
  const response = await fetch(new URL('game.wasm', import.meta.url));
  if (!response.ok) throw new Error('Could not load the game engine');
  const [wasm, ground, sprites] = await Promise.all([
    WebAssembly.instantiateStreaming(response), loadImage(new URL('arena.webp', import.meta.url)),
    loadImage(new URL('sprites.webp', import.meta.url)),
  ]);
  engine = wasm.instance.exports;
  backdrop = ground;
  atlas = sprites;
  renderLegacy();
  showScreen('launch', 'The descent', 'Hollow Crown',
    'Rise from the kiln. Rebuild your body from the fallen and break the crown.', 'Begin descent', false);
  requestAnimationFrame(frame);
}

function axis(input, left, right, up, down) {
  return input.some(Boolean) ? input
    : [Number(keys.has(right)) - Number(keys.has(left)), Number(keys.has(down)) - Number(keys.has(up))];
}

function touchStick(id) {
  const pad = byId(id);
  const thumb = pad.querySelector('i');
  let pointer = null;
  function drag(event) {
    if (pointer !== event.pointerId) return;
    const rect = pad.getBoundingClientRect();
    const x = event.clientX - rect.x - rect.width / 2;
    const y = event.clientY - rect.y - rect.height / 2;
    const distance = Math.hypot(x, y);
    const radius = rect.width * 0.3;
    axes[id] = distance > radius * 0.2 ? [x / Math.max(distance, radius), y / Math.max(distance, radius)] : [0, 0];
    thumb.style.transform = `translate(${axes[id][0] * radius}px,${axes[id][1] * radius}px)`;
  }
  function stop(event) {
    if (event && pointer !== event.pointerId) return;
    pointer = null;
    axes[id] = [0, 0];
    thumb.style.transform = '';
  }
  pad.addEventListener('pointerdown', event => {
    if (screen !== 'play' || pointer !== null) return;
    pointer = event.pointerId;
    pad.setPointerCapture(pointer);
    drag(event);
  });
  pad.addEventListener('pointermove', drag);
  for (const event of ['pointerup', 'pointercancel', 'lostpointercapture']) pad.addEventListener(event, stop);
  return stop;
}

const releaseSticks = ['move', 'aim'].map(touchStick);

function releaseInput() {
  keys.clear();
  mouse = null;
  dashRequested = false;
  releaseSticks.forEach(stop => stop());
}
window.addEventListener('blur', releaseInput);
document.addEventListener('visibilitychange', () => {
  if (document.hidden && screen === 'play') togglePause();
});
document.addEventListener('keydown', event => {
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  if (key === 'Escape' && !event.repeat && ['play', 'pause'].includes(screen)) {
    event.preventDefault();
    togglePause();
    return;
  }
  if (screen !== 'play' || event.ctrlKey || event.altKey || event.metaKey
    || !keyboard.has(key) || event.target instanceof HTMLSelectElement) return;
  if (key === ' ' && event.target instanceof HTMLButtonElement) return;
  event.preventDefault();
  keys.add(key);
  if (key === 'q' && !event.repeat) setMode(1 - mode);
  if (key === ' ' && !event.repeat) dashRequested = true;
});
document.addEventListener('keyup', event => keys.delete(event.key.length === 1 ? event.key.toLowerCase() : event.key));
overlay.addEventListener('keydown', event => {
  if (event.key !== 'Tab') return;
  const actions = [...overlay.querySelectorAll('button:enabled, select:enabled')].filter(action => action.getClientRects().length);
  const focused = actions.indexOf(document.activeElement);
  const edge = event.shiftKey ? 0 : actions.length - 1;
  if (focused !== -1 && focused !== edge) return;
  event.preventDefault();
  (actions[event.shiftKey ? actions.length - 1 : 0] ?? byId('title')).focus({preventScroll: true});
});

function aimAtPointer(event) {
  const bounds = canvas.getBoundingClientRect();
  mouse = [(event.clientX - bounds.x) * width / bounds.width, (event.clientY - bounds.y) * height / bounds.height];
}
canvas.addEventListener('pointerdown', event => {
  if (screen !== 'play' || event.pointerType !== 'mouse' || event.button !== 0) return;
  canvas.setPointerCapture(event.pointerId);
  aimAtPointer(event);
});
canvas.addEventListener('pointermove', event => { if (mouse) aimAtPointer(event); });
for (const event of ['pointerup', 'pointercancel', 'lostpointercapture']) canvas.addEventListener(event, () => { mouse = null; });

function setMode(nextMode) {
  mode = nextMode;
  engine.set_ranged(mode);
  byId('melee').setAttribute('aria-pressed', String(mode === 0));
  byId('ranged').setAttribute('aria-pressed', String(mode === 1));
}
byId('melee').addEventListener('click', event => {
  setMode(0);
  returnToArena(event);
});
byId('ranged').addEventListener('click', event => {
  setMode(1);
  returnToArena(event);
});
byId('dash').addEventListener('click', () => {
  dashRequested = true;
  canvas.focus({preventScroll: true});
});
byId('pause').addEventListener('click', togglePause);
byId('start').addEventListener('click', () => {
  if (screen !== 'pause') {
    engine.restart_seeded(crypto.getRandomValues(new Uint32Array(1))[0], boonId);
    clearMotion();
    setMode(0);
  }
  resume();
});

function resume() {
  releaseInput();
  screen = 'play';
  setOverlayVisible(false);
  canvas.focus({preventScroll: true});
}

function returnToArena(event) {
  if (event.detail > 0) canvas.focus({preventScroll: true});
}

function setOverlayVisible(visible) {
  overlay.hidden = !visible;
  for (const element of outsideDialog) element.inert = visible;
}

function showScreen(next, kicker, title, message, action, focus = true) {
  releaseInput();
  screen = next;
  byId('scene-kicker').textContent = kicker;
  byId('title').textContent = title;
  byId('message').textContent = message;
  byId('launch-help').hidden = next !== 'launch';
  byId('choices').hidden = next !== 'reward';
  byId('legacy').hidden = !['launch', 'end'].includes(next);
  byId('start').hidden = !action;
  byId('start').textContent = action;
  byId('start').disabled = ['launch', 'end'].includes(next) && !legacy.unlocked.includes(boonId);
  setOverlayVisible(true);
  if (focus) byId('title').focus({preventScroll: true});
}

function togglePause() {
  if (screen === 'pause') resume();
  else if (screen === 'play') showScreen('pause', 'Descent suspended', 'Paused', 'Take a breath.', 'Resume descent');
}

function showRewards() {
  const choices = byId('choices');
  choices.replaceChildren();
  for (let index = 0; index < 3; index++) {
    const relic = relics[engine.reward_option(index)];
    if (!relic) continue;
    const [name, effect] = relic;
    const choice = document.createElement('button');
    choice.type = 'button';
    const label = document.createElement('strong');
    label.textContent = name;
    choice.append(label, effect);
    choice.addEventListener('click', () => {
      engine.choose_reward(index);
      if (!engine.value(state.reward)) resume();
    });
    choices.append(choice);
  }
  showScreen('reward', 'Chamber clear', 'Claim a relic', 'Choose one upgrade for the rest of this descent.', '');
}

async function finishRun(end) {
  screen = 'finishing';
  const victory = end === 2;
  const depth = engine.value(state.room) + 1;
  const kills = engine.value(state.kills);
  const completed = await recordRun(legacy, {depth, kills, victory});
  legacy = completed.legacy;
  renderLegacy();
  showScreen('end', victory ? 'Descent complete' : 'Descent ended', victory ? 'Crown shattered' : 'Golem shattered',
    `Chamber ${depth} · ${kills} defeated · +${emberCount(completed.earned)}`, 'Begin new descent');
}

function emberCount(count) {
  return `${count} ${count === 1 ? 'ember' : 'embers'}`;
}

function renderLegacy() {
  const select = byId('boon');
  select.replaceChildren(...boons.map(boon => new Option(
    legacy.unlocked.includes(boon.id) ? boon.label : `${boon.label} · ${boon.cost} embers`, boon.id)));
  select.value = String(boonId);
  const boon = boons.find(option => option.id === boonId);
  const locked = !legacy.unlocked.includes(boonId);
  byId('buy').hidden = !locked;
  byId('buy').disabled = legacy.embers < boon.cost;
  byId('buy').textContent = `Unlock for ${boon.cost} embers`;
  byId('start').disabled = locked;
  byId('boon-description').textContent = boon.description;
  const crowns = legacy.wins === 1 ? 'crown' : 'crowns';
  byId('legacy-stats').textContent = `${emberCount(legacy.embers)} · Best chamber ${legacy.bestDepth || '—'} · ${legacy.wins} ${crowns} broken`;
}
byId('boon').addEventListener('change', event => {
  boonId = Number(event.target.value);
  renderLegacy();
  byId('boon').focus({preventScroll: true});
});
byId('buy').addEventListener('click', async () => {
  const select = byId('boon');
  select.disabled = true;
  byId('buy').disabled = true;
  try {
    legacy = await purchaseBoon(legacy, boonId);
  } finally {
    select.disabled = false;
    renderLegacy();
  }
  const focus = legacy.unlocked.includes(boonId) ? byId('start') : select;
  focus.focus({preventScroll: true});
});

const slot = byId('part');
const stock = byId('material');
const equip = byId('equip');
equip.addEventListener('click', event => {
  if (stock.value !== '') engine.equip(Number(slot.value), Number(stock.value));
  returnToArena(event);
});
slot.addEventListener('change', updateEquip);
stock.addEventListener('change', updateEquip);

function updateEquip() {
  if (!engine) return;
  const choice = stock.value;
  const part = Number(slot.value);
  const combat = engine.value(state.enemies) !== 0;
  equip.disabled = screen !== 'play' || choice === '' || combat || Number(choice) === engine.material(part, 0);
  byId('effect').textContent = choice === '' ? 'Collect a fragment to reforge.' : partEffects[part][Number(choice)];
}

function updateHud(value) {
  const room = value(state.room);
  const layout = value(state.layout);
  const enemies = value(state.enemies);
  const hp = Math.ceil(value(state.hp));
  const maxHp = value(state.maxHp);
  const dash = value(state.dash);
  const nextHud = [room, layout, enemies, hp, maxHp, dash > 0, screen].join('/');
  if (nextHud !== hudKey) {
    hudKey = nextHud;
    byId('room').textContent = rooms[room];
    const pillars = value(state.pillars);
    byId('formation').textContent = `${formations[layout]} · ${pillars} pillars`;
    byId('depth').textContent = `Chamber ${room + 1} / ${value(state.totalRooms)}`;
    const gate = room + 1 === value(state.totalRooms) ? 'Crown broken' : value(state.reward) ? 'Relic awaits' : 'East gate open →';
    byId('encounter').textContent = enemies ? `${enemies} ${enemies === 1 ? 'enemy' : 'enemies'}` : gate;
    byId('health').max = maxHp;
    byId('health').value = hp;
    byId('hp').textContent = `${hp} / ${maxHp}`;
    byId('dash-status').textContent = dash > 0 ? 'Recharging' : 'Ready';
    for (const id of ['pause', 'melee', 'ranged']) byId(id).disabled = screen !== 'play';
    byId('dash').disabled = screen !== 'play' || dash > 0;
    byId('forge-status').textContent = screen !== 'play' || enemies
      ? 'Walk over glowing fragments to collect salvage. Reforge after clearing a chamber.'
      : 'Forge open. Reforging returns the replaced material to your salvage.';
    updateEquip();
  }
  byId('dash-meter').value = 1 - dash;
  const counts = materials.map((_, index) => engine.material(index, 1));
  const equipped = parts.map((_, index) => engine.material(index, 0));
  const nextWorkshop = counts.join(',') + '/' + equipped.join(',');
  if (nextWorkshop === workshopKey) return;
  workshopKey = nextWorkshop;
  const previous = stock.value;
  const options = counts.flatMap((count, index) => count ? [new Option(`${materials[index]} × ${count}`, index)] : []);
  stock.replaceChildren(...(options.length ? options : [new Option('Bag empty', '')]));
  if (options.some(option => option.value === previous)) stock.value = previous;
  byId('loadout').replaceChildren(...equipped.map((material, index) => {
    const part = document.createElement('div');
    part.style.setProperty('--material', materialColors[material]);
    const label = document.createElement('b');
    label.textContent = `${parts[index]} · ${materials[material]}`;
    const effect = document.createElement('span');
    effect.textContent = partEffects[index][material];
    part.append(label, effect);
    return part;
  }));
  byId('salvage').replaceChildren(...counts.map((count, material) => {
    const tag = document.createElement('span');
    tag.style.setProperty('--material', materialColors[material]);
    tag.textContent = `${materials[material]} ${count}`;
    return tag;
  }));
  updateEquip();
}

function frame(now) {
  const time = motion.matches ? 0 : now / 1000;
  const dt = Math.min(0.034, (now - lastFrame) / 1000);
  lastFrame = now;
  const {value} = engine;
  if (screen === 'play') {
    const move = axis(axes.move, 'a', 'd', 'w', 's');
    const x = value(state.x), y = value(state.y), room = value(state.room);
    const aim = mouse ? [mouse[0] - x, mouse[1] - y]
      : axis(axes.aim, 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown');
    if (dashRequested) {
      engine.dodge(...move);
      dashRequested = false;
    }
    const dashing = value(state.dashing);
    engine.tick(dt, ...move, ...aim);
    if (room !== value(state.room)) clearMotion();
    else updateMotion(value, x, y, dashing, dt);
    const end = value(state.end);
    if (end) finishRun(end);
    else if (value(state.reward)) showRewards();
  }
  draw(value, time);
  updateHud(value);
  requestAnimationFrame(frame);
}

function clearMotion() {
  wake = [];
  playerLean = 0;
  wallHit = null;
  wallContact = false;
}

function updateMotion(value, previousX, previousY, dashing, dt) {
  if (dt === 0) return;
  const x = value(state.x), y = value(state.y);
  const vx = (x - previousX) / dt;
  const vy = (y - previousY) / dt;
  playerLean = motion.matches ? 0 : Math.max(-.21, Math.min(.21, vx / 2200));
  wake = wake.filter(point => (point.life -= dt) > 0);
  if (dashing && !motion.matches && Math.hypot(vx, vy) > 150) {
    wake.push({x: previousX, y: previousY, life: .12});
  }
  if (wallHit) {
    wallHit.life -= dt;
    if (wallHit.life <= 0) wallHit = null;
  }
  const blocked = dashing && Math.hypot(vx, vy) < 70 && nearStone(value, x, y, 800 * dt);
  if (blocked && !wallContact) wallHit = {x, y, life: .2};
  wallContact = blocked;
}

function nearStone(value, x, y, dashStep) {
  if (x <= 37 + dashStep || x >= width - 37 - dashStep
    || y <= 51 + dashStep || y >= height - 45 - dashStep) return true;
  for (let index = 0; index < value(state.pillars); index++) {
    if (Math.hypot(x - engine.entity(3, index, 0), y - engine.entity(3, index, 1)) <= 43 + dashStep) return true;
  }
  return false;
}

const sprites = [
  [0, 0, .5, .443],
  [.5, 0, .5, .443],
  [0, .443, .5, .557],
  [.5, .443, .5, .557],
];

function sprite(id, x, y, size, facing = 1, filter = 'none', lean = 0) {
  const [left, top, sw, sh] = sprites[id];
  const tall = size * sh * atlas.height / (sw * atlas.width);
  disc(x, y - 2, size * .31, '#05070991', .33);
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(lean);
  ctx.scale(facing, 1);
  ctx.filter = filter;
  ctx.drawImage(atlas, left*atlas.width, top*atlas.height, sw*atlas.width, sh*atlas.height,
    -size/2, -tall+4, size, tall);
  ctx.restore();
}

function disc(x, y, radius, fill, ratio = 1, stroke) {
  ctx.beginPath();
  ctx.ellipse(x, y, radius, radius * ratio, 0, 0, Math.PI * 2);
  ctx.fillStyle = fill;
  ctx.fill();
  if (stroke) {
    ctx.strokeStyle = stroke;
    ctx.stroke();
  }
}

function light(x, y, radius, color) {
  const halo = ctx.createRadialGradient(x, y, 0, x, y, radius);
  halo.addColorStop(0, color);
  halo.addColorStop(1, '#0000');
  disc(x, y, radius, halo);
}

function draw(value, time) {
  const room = value(state.room);
  const layout = value(state.layout);
  const enemyCount = value(state.enemies);
  ctx.drawImage(backdrop, 0, 0, width, height);
  ctx.fillStyle = chamberLight[room];
  ctx.fillRect(0, 0, width, height);

  if (!enemyCount && room + 1 < value(state.totalRooms)) {
    const sealed = value(state.reward);
    light(957, 300, 91, sealed ? '#e6ab5399' : '#7bf8e299');
    ctx.fillStyle = sealed ? '#f5c27b' : '#b7fff0';
    ctx.font = 'bold 35px system-ui';
    ctx.fillText(sealed ? '◇' : '››', 925, 312);
  }
  for (let index = 0; index < 19; index++) {
    const x = (index * 271 + layout * 43 + time * (8 + index % 4)) % width;
    const y = (index * 163 - 19 * time) % height;
    disc(x, (y + height) % height, 1 + index % 3 * .4, room >= 4 ? '#74dca676' : '#ffbd7965');
  }

  const actors = [];
  const {entity} = engine;
  for (let index = 0; index < value(state.pillars); index++) {
    const x = entity(3, index, 0), y = entity(3, index, 1);
    disc(x, y, 43, '#19171178', 1, '#c3a47565');
    disc(x, y, 38, '#0f120e9b', 1, '#ab875249');
    actors.push([y, () => sprite(3, x, y+20, 92)]);
  }
  for (let index = 0; index < enemyCount; index++) {
    const x = entity(0, index, 0), y = entity(0, index, 1);
    const kind = entity(0, index, 2), windup = entity(0, index, 3);
    const hp = entity(0, index, 6);
    const impact = Math.min(1, entity(0, index, 9) / (kind >= 2 ? 80 : 320));
    const phase = kind >= 2 && entity(0, index, 8);
    if (windup > 0) {
      const targetX = entity(0, index, 4), targetY = entity(0, index, 5);
      const attack = entity(0, index, 7);
      if (attack === 2 || attack === 4 || attack === 6) {
        const angles = attack === 2 ? [0]
          : attack === 6 ? [-.74, -.49, -.24, 0, .24, .49, .74] : [-.5, -.25, 0, .25, .5];
        telegraphLine(x, y, targetX, targetY, angles);
      } else if (attack) {
        const radius = attack === 1 ? 61 : attack === 3 ? 100 : 84;
        telegraphCircle(targetX, targetY, radius, windup);
        if (attack === 5) telegraphCircle(x, y, 106, windup);
      }
    }
    const bob = motion.matches ? 0 : Math.sin(time*(kind === 1 ? 14 : 7)+index) * 2;
    const size = [91, 73, 158, 177][kind];
    actors.push([y, () => {
      if (phase) light(x, y - 32, 90, '#ff4e3b91');
      const filter = ['hue-rotate(26deg) brightness(1.25)', 'none', 'none', 'hue-rotate(315deg) saturate(1.35)'][kind];
      sprite(kind >= 2 ? 2 : 1, x, y+18+bob, size, x < value(state.x) ? 1 : -1,
        impact > .24 ? `${filter === 'none' ? '' : filter} brightness(${1 + .85 * impact})` : filter);
      if (kind >= 2) paintBossHealth(x, Math.max(70, y - size * .82), hp, kind, phase);
      if (impact > .14) paintImpact(x, y - size * .42, impact, '#ffd699');
    }]);
  }
  for (let index = 0; index < value(state.loot); index++) {
    const x = entity(2, index, 0), y = entity(2, index, 1);
    const float = motion.matches ? 0 : Math.sin(time*4+index)*5;
    light(x, y-15, 24, '#ffe4a280');
    ctx.save();
    ctx.translate(x, y-15+float);
    ctx.rotate(Math.PI/4);
    ctx.fillStyle = materialColors[entity(2, index, 2)];
    ctx.fillRect(-6, -6, 12, 12);
    ctx.strokeStyle = '#faffed';
    ctx.strokeRect(-6, -6, 12, 12);
    ctx.restore();
  }

  const x = value(state.x), y = value(state.y);
  const aimX = value(state.aimX), aimY = value(state.aimY);
  const slash = value(state.slash);
  if (slash > 0) paintSlash(x, y, Math.atan2(aimY, aimX), slash);
  if (!motion.matches) paintWake();

  actors.push([y, () => {
    disc(x, y+12, 27, '#77f0e867', .26);
    if (value(state.dashing)) {
      light(x, y-24, 80, '#7bffecc2');
      disc(x, y+9, 41, '#b8fff05c', .42, '#c6fff0');
    }
    if (value(state.hurt) > .25) light(x, y-24, 64, '#ff633e91');
    const bob = motion.matches ? 0 : Math.sin(time * 9) * 2;
    const torso = engine.material(0, 0);
    const filter = ['none', 'saturate(.6) hue-rotate(22deg)', 'hue-rotate(49deg)', 'hue-rotate(300deg)'][torso];
    sprite(0, x, y+14+bob, 108, aimX < -0.1 ? -1 : 1, filter, playerLean);
  }]);
  actors.sort(([left], [right]) => left - right).forEach(([, paint]) => paint());

  if (wallHit) paintImpact(wallHit.x, wallHit.y + 5, wallHit.life / .2, '#c6fff0');
  paintProjectiles(entity, 1, value(state.shots), ['#70ffefb0', '#8bf7edbd', '#d7fff1']);
  paintProjectiles(entity, 4, value(state.enemyShots), ['#fa5b36c4', '#ff8b67', '#fff0bd']);
}

function paintSlash(x, y, angle, slash) {
  const strength = Math.min(1, slash / .17);
  const spread = motion.matches ? 1.11 : .9 + .21 * (1 - strength);
  ctx.save();
  ctx.globalAlpha = Math.min(1, strength * 1.7);
  ctx.beginPath();
  ctx.arc(x, y, 111, angle - spread, angle + spread);
  ctx.arc(x, y, 72, angle + spread, angle - spread, true);
  ctx.closePath();
  ctx.fillStyle = '#f8aa6559';
  ctx.fill();
  ctx.beginPath();
  ctx.arc(x, y, 107, angle - spread, angle + spread);
  ctx.strokeStyle = '#ffcf7e';
  ctx.lineWidth = 8;
  ctx.lineCap = 'round';
  ctx.stroke();
  ctx.strokeStyle = '#fff4bd';
  ctx.lineWidth = 2;
  ctx.stroke();
  ctx.restore();
}

function paintWake() {
  ctx.save();
  for (const point of wake) {
    ctx.globalAlpha = point.life / .12;
    disc(point.x, point.y + 8, 24 - point.life * 65, '#80e7d980', .36);
  }
  ctx.restore();
}

function paintImpact(x, y, strength, color) {
  const expansion = motion.matches ? 0 : 1 - strength;
  const radius = 13 + expansion * 16;
  ctx.save();
  ctx.globalAlpha = Math.min(.95, strength * 1.6);
  ctx.strokeStyle = color;
  ctx.lineWidth = 2;
  ctx.beginPath();
  for (let index = 0; index < 7; index++) {
    const direction = index * Math.PI * 2 / 7 + .13;
    const dx = Math.cos(direction), dy = Math.sin(direction);
    ctx.moveTo(x + dx * radius, y + dy * radius);
    ctx.lineTo(x + dx * (radius + 12), y + dy * (radius + 12));
  }
  ctx.stroke();
  ctx.restore();
}

function telegraphCircle(x, y, radius, windup) {
  disc(x, y, radius, '#e6373d55', 1, '#ff825c');
  disc(x, y, Math.max(2, radius * (1 - windup)), '#ed4d4666', 1, '#ffb28c');
}

function telegraphLine(x, y, targetX, targetY, angles) {
  const heading = Math.atan2(targetY - y, targetX - x);
  ctx.save();
  ctx.strokeStyle = '#ff936bbb';
  ctx.lineWidth = 3;
  ctx.setLineDash([9, 7]);
  ctx.beginPath();
  for (const spread of angles) {
    const angle = heading + spread;
    ctx.moveTo(x, y);
    ctx.lineTo(x + Math.cos(angle) * width, y + Math.sin(angle) * width);
  }
  ctx.stroke();
  ctx.restore();
}

function paintBossHealth(x, y, hp, kind, phase) {
  const name = kind === 2 ? 'Kiln Warden' : 'Crown Warden';
  ctx.save();
  ctx.font = 'bold 14px system-ui';
  ctx.textAlign = 'center';
  ctx.fillStyle = '#fff0cf';
  ctx.fillText(phase ? `${name} · Enraged` : name, x, y - 7);
  ctx.fillStyle = '#2c171d';
  ctx.fillRect(x - 53, y, 106, 6);
  ctx.fillStyle = '#ff746a';
  ctx.fillRect(x - 53, y, 106 * hp / (kind === 2 ? 155 : 230), 6);
  ctx.restore();
}

function paintProjectiles(entity, group, count, [halo, trail, core]) {
  for (let index = 0; index < count; index++) {
    const sx = entity(group, index, 0), sy = entity(group, index, 1);
    light(sx, sy, 25, halo);
    ctx.beginPath();
    ctx.moveTo(sx - entity(group, index, 2) * 28, sy - entity(group, index, 3) * 28);
    ctx.lineTo(sx, sy);
    ctx.strokeStyle = trail;
    ctx.lineWidth = 4;
    ctx.stroke();
    disc(sx, sy, 5, core);
  }
}

startClient().catch(error => {
  byId('start').textContent = 'Unavailable';
  byId('message').textContent = 'The game could not load. Reload this page to retry.';
  console.error(error);
});
