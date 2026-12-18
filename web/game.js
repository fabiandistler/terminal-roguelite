const byId = id => document.getElementById(id);
const canvas = byId('arena');
const ctx = canvas.getContext('2d');
const {width, height} = canvas;
const keys = new Set();
const axes = {move: [0, 0], aim: [0, 0]};
const keyboard = new Set(['w', 'a', 's', 'd', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'q']);
const rooms = ['The Kiln', 'Root Vault', 'The Hollow Crown'];
const materials = ['Clay', 'Iron', 'Rootwood', 'Basalt'];
const materialColors = ['#eaac7a', '#b9dfff', '#a8ed94', '#ddabd9'];
const motion = matchMedia('(prefers-reduced-motion: reduce)');
let engine, atlas, backdrop, active = false;
let mouse = null;
let lastFrame = 0;
let hudKey = '';
let workshopKey = '';
let mode = 0;

const state = {room: 0, x: 1, y: 2, hp: 3, aimX: 4, aimY: 5, slash: 6, end: 7,
  enemies: 9, shots: 10, loot: 11, hurt: 12};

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
  byId('start').disabled = false;
  byId('start').textContent = 'Start run';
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
    thumb.style.transform = `translate(${axes[id][0]*radius}px,${axes[id][1]*radius}px)`;
  }
  function stop(event) {
    if (event && pointer !== event.pointerId) return;
    pointer = null;
    axes[id] = [0, 0];
    thumb.style.transform = '';
  }
  pad.addEventListener('pointerdown', event => {
    if (pointer !== null) return;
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
  releaseSticks.forEach(stop => stop());
}
window.addEventListener('blur', releaseInput);
document.addEventListener('visibilitychange', () => { if (document.hidden) releaseInput(); });
document.addEventListener('keydown', event => {
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  if (!active || !keyboard.has(key) || event.target instanceof HTMLSelectElement) return;
  event.preventDefault();
  keys.add(key);
  if (key === 'q' && !event.repeat) setMode(1 - mode);
});
document.addEventListener('keyup', event => keys.delete(event.key.length === 1 ? event.key.toLowerCase() : event.key));

function aimAtPointer(event) {
  const bounds = canvas.getBoundingClientRect();
  mouse = [(event.clientX - bounds.x) * width / bounds.width, (event.clientY - bounds.y) * height / bounds.height];
}
canvas.addEventListener('pointerdown', event => {
  if (!active || event.pointerType !== 'mouse' || event.button !== 0) return;
  canvas.setPointerCapture(event.pointerId);
  aimAtPointer(event);
});
canvas.addEventListener('pointermove', event => { if (mouse) aimAtPointer(event); });
for (const event of ['pointerup', 'pointercancel', 'lostpointercapture']) canvas.addEventListener(event, () => { mouse = null; });

function setMode(nextMode) {
  if (!engine) return;
  mode = nextMode;
  engine.set_ranged(mode);
  byId('melee').setAttribute('aria-pressed', String(mode === 0));
  byId('ranged').setAttribute('aria-pressed', String(mode === 1));
}
byId('melee').addEventListener('click', () => setMode(0));
byId('ranged').addEventListener('click', () => setMode(1));
byId('start').addEventListener('click', () => {
  engine.restart();
  setMode(0);
  releaseInput();
  active = true;
  byId('overlay').hidden = true;
  canvas.focus();
});

const bodyPart = new Option('Torso', 0);
const slot = document.createElement('select');
slot.setAttribute('aria-label', 'Body part');
slot.replaceChildren(bodyPart, new Option('Arms', 1), new Option('Legs', 2));
const stock = document.createElement('select');
stock.setAttribute('aria-label', 'Available material');
byId('parts').append(slot, stock);
const equip = byId('equip');
equip.addEventListener('click', () => {
  if (stock.value !== '') engine.equip(Number(slot.value), Number(stock.value));
});
slot.addEventListener('change', () => { workshopKey = ''; });
stock.addEventListener('change', updateEquip);

function updateEquip() {
  equip.disabled = !active || stock.value === '' || engine.value(state.enemies) !== 0
    || Number(stock.value) === engine.material(Number(slot.value), 0);
}

function updateHud(room, hp) {
  const exact = Math.ceil(hp);
  const nextHud = room + ':' + exact;
  if (nextHud !== hudKey) {
    hudKey = nextHud;
    byId('room').textContent = rooms[room];
    byId('depth').textContent = room + 1 + ' / 3';
    byId('health').value = exact;
    byId('hp').textContent = exact;
  }
  const counts = materials.map((_, index) => engine.material(index, 1));
  const equipped = [0, 1, 2].map(index => engine.material(index, 0));
  const nextWorkshop = counts.join('') + '/' + equipped.join('');
  if (nextWorkshop !== workshopKey) {
    workshopKey = nextWorkshop;
    const previous = stock.value;
    const options = counts.flatMap((count, index) => count ? [new Option(materials[index] + ' × ' + count, index)] : []);
    stock.replaceChildren(...(options.length ? options : [new Option('Bag empty', '')]));
    if (options.some(option => option.value === previous)) stock.value = previous;
    for (const [index, name] of ['Torso', 'Arms', 'Legs'].entries()) {
      slot.options[index].textContent = name + ' · ' + materials[equipped[index]];
    }
  }
  updateEquip();
}

function frame(now) {
  const time = motion.matches ? 0 : now / 1000;
  const dt = Math.min(0.034, (now - lastFrame) / 1000);
  lastFrame = now;
  const {value} = engine;
  if (active) {
    const move = axis(axes.move, 'a', 'd', 'w', 's');
    const aim = mouse ? [mouse[0] - value(state.x), mouse[1] - value(state.y)]
      : axis(axes.aim, 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown');
    engine.tick(dt, ...move, ...aim);
    const end = value(state.end);
    if (end) {
      active = false;
      releaseInput();
      byId('title').textContent = end === 2 ? 'Crown shattered' : 'Golem shattered';
      byId('start').textContent = 'New run';
      byId('overlay').hidden = false;
    }
  }
  draw(value, time);
  updateHud(value(state.room), value(state.hp));
  requestAnimationFrame(frame);
}

const sprites = [
  [0, 0, .5, .443],
  [.5, 0, .5, .443],
  [0, .443, .5, .557],
  [.5, .443, .5, .557],
];

function sprite(id, x, y, size, facing = 1, filter = 'none') {
  const [left, top, sw, sh] = sprites[id];
  const tall = size * sh * atlas.height / (sw * atlas.width);
  disc(x, y - 2, size * .31, '#05070991', .33);
  ctx.save();
  ctx.translate(x, y);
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
  const enemyCount = value(state.enemies);
  ctx.drawImage(backdrop, 0, 0, width, height);
  if (room) {
    ctx.fillStyle = room === 1 ? '#07584442' : '#6c284742';
    ctx.fillRect(0, 0, width, height);
  }

  if (!enemyCount && room < 2) {
    light(957, 300, 91, '#7bf8e299');
    ctx.fillStyle = '#b7fff0';
    ctx.font = 'bold 35px system-ui';
    ctx.fillText('››', 925, 312);
  }
  for (let index = 0; index < 19; index++) {
    const x = (index * 271 + time * (8 + index % 4)) % width;
    const y = (index * 163 - 19 * time) % height;
    disc(x, (y + height) % height, 1 + index % 3 * .4, room === 1 ? '#74dca676' : '#ffbd7965');
  }

  const actors = [];
  const {entity} = engine;
  for (let index = 0; index < 2; index++) {
    const x = entity(3, index, 0), y = entity(3, index, 1);
    actors.push([y, () => sprite(3, x, y+20, 92)]);
  }
  for (let index = 0; index < enemyCount; index++) {
    const x = entity(0, index, 0), y = entity(0, index, 1);
    const kind = entity(0, index, 2), windup = entity(0, index, 3);
    const hp = entity(0, index, 6);
    if (windup > 0) {
      const targetX = entity(0, index, 4), targetY = entity(0, index, 5);
      disc(targetX, targetY, 101, '#e6373d55', 1, '#ff825c');
      disc(targetX, targetY, Math.max(2, 101*(1-windup/.83)), '#ed4d4666', 1, '#ffb28c');
    }
    const bob = Math.sin(time*(kind === 1 ? 14 : 7)+index) * 2;
    const size = [91, 73, 158][kind];
    actors.push([y, () => {
      sprite(kind === 2 ? 2 : 1, x, y+18+bob, size, x < value(state.x) ? 1 : -1,
        kind === 0 ? 'hue-rotate(26deg) brightness(1.25)' : 'none');
      if (kind === 2) {
        ctx.fillStyle = '#2c171d';
        ctx.fillRect(x-45, y-139, 90, 5);
        ctx.fillStyle = '#ff746a';
        ctx.fillRect(x-45, y-139, 90*hp/155, 5);
      }
    }]);
  }
  for (let index = 0; index < value(state.loot); index++) {
    const x = entity(2, index, 0), y = entity(2, index, 1);
    const float = Math.sin(time*4+index)*5;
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
  if (value(state.slash) > 0) {
    const angle = Math.atan2(aimY, aimX);
    ctx.save();
    ctx.globalAlpha = Math.min(1, value(state.slash)*9);
    ctx.beginPath();
    ctx.arc(x, y, 108, angle-1.11, angle+1.11);
    ctx.arc(x, y, 84, angle+1.11, angle-1.11, true);
    ctx.closePath();
    ctx.fillStyle = '#ffca81b8';
    ctx.strokeStyle = '#fff4bd';
    ctx.lineWidth = 3;
    ctx.fill();
    ctx.stroke();
    ctx.restore();
  }

  actors.push([y, () => {
    disc(x, y+12, 27, '#77f0e867', .26);
    if (value(state.hurt) > .25) light(x, y-24, 64, '#ff633e91');
    const bob = Math.sin(time * 9) * 2;
    const torso = engine.material(0, 0);
    const filter = ['none', 'saturate(.6) hue-rotate(22deg)', 'hue-rotate(49deg)', 'hue-rotate(300deg)'][torso];
    sprite(0, x, y+14+bob, 108, aimX < -0.1 ? -1 : 1, filter);
  }]);
  actors.sort(([left], [right]) => left - right).forEach(([, paint]) => paint());

  for (let index = 0; index < value(state.shots); index++) {
    const sx = entity(1, index, 0), sy = entity(1, index, 1);
    light(sx, sy, 25, '#70ffefb0');
    ctx.beginPath();
    ctx.moveTo(sx-entity(1,index,2)*28, sy-entity(1,index,3)*28);
    ctx.lineTo(sx, sy);
    ctx.strokeStyle = '#8bf7edbd';
    ctx.lineWidth = 4;
    ctx.stroke();
    disc(sx, sy, 5, '#d7fff1');
  }
}

startClient().catch(error => {
  byId('start').textContent = 'Unavailable';
  byId('message').textContent = 'The game could not load. Reload this page to retry.';
  console.error(error);
});
