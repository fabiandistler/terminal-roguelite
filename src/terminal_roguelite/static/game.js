import {paint} from './arena.js';

const byId = id => document.getElementById(id);
const context = byId('arena').getContext('2d');
const held = new Set();
const axes = {move: [0, 0], aim: [0, 0]};
const initialView = {
  clear: false, enemies: [], strike: null, projectiles: [], pickups: [],
  pillars: [[9, 3], [17, 11]], player: [9, 8], aim: [1, 0],
  parts: {torso: 'clay', arms: 'clay', legs: 'clay'},
  materials: {clay: {color: '#c58365'}},
};
let socket;
let view;
let inventoryKey = '';
let partsKey = '';

function send(packet) {
  if (socket?.readyState === WebSocket.OPEN && socket.bufferedAmount < 2048) {
    socket.send(JSON.stringify(packet));
  }
}

function keyboardAxis(left, right, up, down) {
  return [Number(held.has(right)) - Number(held.has(left)), Number(held.has(down)) - Number(held.has(up))];
}

function sendAxes() {
  const move = axes.move.some(Boolean) ? axes.move : keyboardAxis('a', 'd', 'w', 's');
  const aim = axes.aim.some(Boolean) ? axes.aim : keyboardAxis('ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown');
  send({move, aim});
}

function stick(id) {
  const pad = byId(id);
  const thumb = pad.querySelector('i');
  let pointer = null;
  function move(event) {
    if (pointer !== event.pointerId) return;
    const rect = pad.getBoundingClientRect();
    const x = (event.clientX - rect.x - rect.width / 2) / (rect.width * .32);
    const y = (event.clientY - rect.y - rect.height / 2) / (rect.height * .32);
    const distance = Math.hypot(x, y);
    const limit = Math.max(1, distance);
    axes[id] = distance > .19 ? [x / limit, y / limit] : [0, 0];
    thumb.style.transform = 'translate(' + axes[id][0] * rect.width * .3 + 'px,' + axes[id][1] * rect.height * .3 + 'px)';
    sendAxes();
  }
  function stop(event) {
    if (event && pointer !== event.pointerId) return;
    pointer = null;
    axes[id] = [0, 0];
    thumb.style.transform = '';
    sendAxes();
  }
  pad.addEventListener('pointerdown', event => {
    if (pointer !== null) return;
    pointer = event.pointerId;
    pad.setPointerCapture(pointer);
    move(event);
  });
  pad.addEventListener('pointermove', move);
  for (const event of ['pointerup', 'pointercancel', 'lostpointercapture']) pad.addEventListener(event, stop);
  return stop;
}

const releaseSticks = ['move', 'aim'].map(stick);
function releaseAll() {
  held.clear();
  releaseSticks.forEach(release => release());
  sendAxes();
}

function overlay(title, copy, button) {
  byId('overlay-title').textContent = title;
  byId('overlay-copy').textContent = copy;
  byId('start').textContent = button;
  byId('overlay').hidden = false;
}

function connect() {
  const protocol = location.protocol === 'https:' ? 'wss:' : 'ws:';
  const connection = new WebSocket(protocol + '//' + location.host + '/play');
  socket = connection;
  byId('start').disabled = true;
  byId('connection').textContent = 'Connecting';
  connection.addEventListener('message', event => {
    if (socket !== connection) return;
    view = JSON.parse(event.data);
    render();
  });
  connection.addEventListener('close', () => {
    if (socket !== connection) return;
    releaseAll();
    byId('start').disabled = false;
    byId('connection').textContent = 'Disconnected';
    overlay('Run disconnected', 'Reconnect to start a new run.', 'Reconnect');
  });
}

function render() {
  paint(context, view);
  byId('connection').textContent = 'Connected';
  byId('depth').textContent = 'Room ' + view.room_index + ' / ' + view.room_count;
  byId('room').textContent = view.room;
  byId('health').max = view.stats.max_health;
  byId('health').value = view.health;
  byId('health-value').textContent = view.health + ' / ' + view.stats.max_health;
  for (const mode of ['melee', 'ranged']) {
    byId(mode).disabled = view.status !== 'playing';
    byId(mode).setAttribute('aria-pressed', String(mode === view.mode));
  }
  byId('hint').textContent = view.clear && view.status === 'playing'
    ? 'Exit through the east gate'
    : matchMedia('(pointer: coarse)').matches ? 'Drag to aim and attack' : 'WASD move · Arrows aim · Q switch';
  updateWorkshop();
  byId('start').disabled = false;
  if (view.status === 'playing') byId('overlay').hidden = true;
  if (view.status === 'victory') overlay('Crown shattered', 'The Warden falls. Your golem leaves the vault intact.', 'New run');
  if (view.status === 'defeat') overlay('Golem shattered', 'Return to the Kiln and try another material build.', 'Try again');
}

function updateWorkshop() {
  const nextParts = JSON.stringify(view.parts);
  if (partsKey !== nextParts) {
    partsKey = nextParts;
    Object.entries(view.parts).forEach(([slot, part], index) => {
      const label = byId('parts').children[index].querySelector('dd');
      label.textContent = part;
      label.style.color = view.materials[part].color;
    });
  }
  const nextInventory = JSON.stringify(view.inventory);
  if (inventoryKey !== nextInventory) {
    inventoryKey = nextInventory;
    const select = byId('material');
    const previous = select.value;
    const options = Object.entries(view.inventory).map(([name, count]) => new Option(name + ' × ' + count, name));
    select.replaceChildren(...(options.length ? options : [new Option('Bag empty', '')]));
    if (previous in view.inventory) select.value = previous;
  }
  byId('workshop-note').textContent = view.clear ? 'Room clear. Parts can be replaced.' : 'Clear the room to replace parts.';
  updateTradeoff();
}

function updateTradeoff() {
  const slot = byId('slot').value;
  const material = byId('material').value;
  const current = view?.materials[view.parts[slot]];
  const candidate = view?.materials[material];
  const ready = view?.clear && view.status === 'playing' && candidate && view.parts[slot] !== material;
  byId('equip').querySelector('button').disabled = !ready;
  const stats = ({torso: [['health', 'integrity'], ['armor', 'armor']], arms: [['damage', 'bonus damage'], ['cadence', 'cooldown ×']], legs: [['speed', 'speed']]})[slot];
  byId('tradeoff').textContent = current && candidate
    ? stats.map(([stat, label]) => label + ' ' + current[stat] + ' → ' + candidate[stat]).join(' · ')
    : '';
}

byId('start').addEventListener('click', () => {
  if (socket?.readyState === WebSocket.OPEN) send({restart: true});
  else connect();
});
for (const mode of ['melee', 'ranged']) byId(mode).addEventListener('click', () => send({mode}));
for (const id of ['slot', 'material']) byId(id).addEventListener('change', updateTradeoff);
byId('equip').addEventListener('submit', event => {
  event.preventDefault();
  send({equip: [byId('slot').value, byId('material').value]});
});
const gameKeys = new Set(['w', 'a', 's', 'd', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'q']);
document.addEventListener('keydown', event => {
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  if (!gameKeys.has(key) || event.target instanceof HTMLSelectElement || view?.status !== 'playing') return;
  event.preventDefault();
  if (key === 'q' && !event.repeat) send({mode: view.mode === 'melee' ? 'ranged' : 'melee'});
  held.add(key);
  sendAxes();
});
document.addEventListener('keyup', event => {
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  if (held.delete(key)) sendAxes();
});
window.addEventListener('blur', releaseAll);
document.addEventListener('visibilitychange', () => { if (document.hidden) releaseAll(); });
setInterval(sendAxes, 50);
paint(context, initialView);
