const WIDTH = 1000;
const HEIGHT = 560;

function point([x, y], rise = 0) {
  return [500 + (x - 12) * (31 + y * .44), 91 + y * 28 - rise];
}

function polygon(ctx, points, fill, stroke) {
  ctx.beginPath();
  points.forEach(([x, y], index) => index ? ctx.lineTo(x, y) : ctx.moveTo(x, y));
  ctx.closePath();
  ctx.fillStyle = fill;
  ctx.fill();
  if (stroke) {
    ctx.strokeStyle = stroke;
    ctx.stroke();
  }
}

function ellipse(ctx, x, y, rx, ry, fill) {
  ctx.beginPath();
  ctx.ellipse(x, y, rx, ry, 0, 0, Math.PI * 2);
  ctx.fillStyle = fill;
  ctx.fill();
}

function floor(ctx, view) {
  const gradient = ctx.createLinearGradient(0, 0, 0, HEIGHT);
  gradient.addColorStop(0, '#131b19');
  gradient.addColorStop(1, '#202b26');
  ctx.fillStyle = gradient;
  ctx.fillRect(0, 0, WIDTH, HEIGHT);
  polygon(ctx, [[0, 0], [24, 0], [24, 14], [0, 14]].map(p => point(p)), '#303d35', '#59675a');
  for (let y = 0; y < 14; y += 2) {
    for (let x = 0; x < 24; x += 2) {
      const corners = [[x, y], [x + 2, y], [x + 2, y + 2], [x, y + 2]];
      const shade = ((x * 53 + y * 27 + x * y * 7) % 17);
      polygon(ctx, corners.map(p => point(p)), y % 4 ? '#303e35' : '#334138', '#25322b');
      const [cx, cy] = point([x + .4, y + .5]);
      ctx.fillStyle = '#afc0a217';
      ctx.fillRect(cx + shade * 2, cy, 1 + shade / 4, 1);
    }
  }
  wall(ctx, [0, 0], [24, 0], 38);
  wall(ctx, [0, 0], [0, 14], 23);
  wall(ctx, [24, 0], [24, 5.85], 23);
  wall(ctx, [24, 8.15], [24, 14], 23);
  const a = [24, 5.85], b = [24, 8.15];
  if (!view.clear) {
    wall(ctx, a, b, 23);
  } else {
    polygon(ctx, [[23, 5.85], a, b, [23, 8.15]].map(p => point(p)), '#d39b5599', '#ffcc80');
  }
  for (const x of [3, 10, 15, 21]) torch(ctx, point([x, .1], 40));
}

function wall(ctx, a, b, height) {
  polygon(ctx, [point(a), point(b), point(b, height), point(a, height)], '#25312c', '#48564a');
  polygon(ctx, [point(a, height), point(b, height), point(b, height + 5), point(a, height + 5)], '#536051');
}

function torch(ctx, [x, y]) {
  const glow = ctx.createRadialGradient(x, y, 0, x, y, 45);
  glow.addColorStop(0, '#f4a55776');
  glow.addColorStop(1, '#f5a55800');
  ellipse(ctx, x, y, 45, 45, glow);
  polygon(ctx, [[x - 6, y + 4], [x + 6, y + 4], [x, y - 10]], '#f5b767');
}

function pillar(ctx, position) {
  const [x, y] = point(position);
  ellipse(ctx, x + 7, y + 2, 24, 9, '#10171399');
  polygon(ctx, [[x-18,y], [x+17,y], [x+17,y-29], [x-18,y-29]], '#4a5b4e', '#687769');
  polygon(ctx, [[x-18,y-29], [x-8,y-39], [x+24,y-39], [x+17,y-29]], '#677768', '#849383');
  polygon(ctx, [[x+17,y], [x+24,y-9], [x+24,y-39], [x+17,y-29]], '#35463a');
}

function player(ctx, view) {
  const [x, y] = point(view.player);
  const { parts, materials } = view;
  const facing = view.aim[0] < -.25 ? -1 : 1;
  ellipse(ctx, x, y, 21, 8, '#10251dcc');
  const legs = materials[parts.legs].color;
  const torso = materials[parts.torso].color;
  const arms = materials[parts.arms].color;
  polygon(ctx, [[x-13,y], [x-11,y-14], [x-2,y-14], [x-2,y]], legs, '#323c31');
  polygon(ctx, [[x+2,y], [x+2,y-14], [x+11,y-14], [x+14,y]], legs, '#323c31');
  polygon(ctx, [[x-14,y-13], [x-17,y-26], [x-8,y-33], [x+11,y-32], [x+16,y-22], [x+11,y-12]], torso, '#ede0a969');
  polygon(ctx, [[x-19,y-27], [x-12,y-23], [x-14,y-12], [x-24,y-14]], arms, '#272c23');
  polygon(ctx, [[x+13,y-25], [x+22,y-24], [x+24,y-13], [x+15,y-11]], arms, '#272c23');
  polygon(ctx, [[x-8,y-29], [x-7,y-42], [x+6,y-45], [x+10,y-36], [x+7,y-29]], torso, '#edddb579');
  ellipse(ctx, x + facing * 4, y - 37, 3.6, 1.8, '#fff0ac');
  if (view.hurt > .18) ellipse(ctx, x, y - 19, 22, 23, '#ff704c55');
}

function enemy(ctx, entry) {
  const [x, y] = point(entry.position);
  const boss = entry.kind === 'warden';
  const size = boss ? 33 : entry.kind === 'skitter' ? 13 : 17;
  ellipse(ctx, x, y + 2, size, size / 3, '#101713a8');
  polygon(ctx, [[x-size,y-4], [x-size*.8,y-size], [x-size*.25,y-size*1.35], [x+size*.7,y-size*1.1], [x+size,y-8], [x+size*.35,y]], boss ? '#9a624d' : '#70815c', boss ? '#d59571' : '#a0ac7a');
  const eyeY = y - size * .65;
  ellipse(ctx, x - size * .24, eyeY, size * .11, 2.5, '#ffc47a');
  ellipse(ctx, x + size * .23, eyeY, size * .11, 2.5, '#ffc47a');
  if (boss) {
    polygon(ctx, [[x-21,y-35], [x-22,y-56], [x-7,y-46], [x,y-61], [x+7,y-46], [x+22,y-56], [x+21,y-35]], '#d99259', '#fbbb75');
    ctx.fillStyle = '#302620';
    ctx.fillRect(x - 25, y - 69, 50, 4);
    ctx.fillStyle = '#e49d6e';
    ctx.fillRect(x - 25, y - 69, 50 * entry.hp / 142, 4);
  }
}

function circlePoints(origin, radius, start = 0, sweep = Math.PI * 2) {
  return Array.from({length: 25}, (_, index) => {
    const angle = start + sweep * index / 24;
    return point([origin[0] + radius * Math.cos(angle), origin[1] + radius * Math.sin(angle)]);
  });
}

function effects(ctx, view) {
  for (const entry of view.enemies) {
    if (entry.windup) polygon(ctx, circlePoints(entry.target, 2.5), '#ed6b5144', '#fa896c');
  }
  if (view.strike) {
    const {origin, direction} = view.strike;
    const angle = Math.atan2(direction[1], direction[0]);
    polygon(ctx, [point(origin), ...circlePoints(origin, 2.45, angle - 1.07, 2.14)], '#fac57a60', '#f9d99b');
  }
}

export function paint(ctx, view) {
  floor(ctx, view);
  effects(ctx, view);
  const actors = [
    ...view.pillars.map(position => [position[1], () => pillar(ctx, position)]),
    ...view.enemies.map(entry => [entry.position[1], () => enemy(ctx, entry)]),
    [view.player[1], () => player(ctx, view)],
  ];
  for (const {position, material} of view.pickups) {
    const [x, y] = point(position);
    polygon(ctx, [[x,y-17], [x+9,y-8], [x,y+1], [x-9,y-8]], view.materials[material].color, '#ead69b');
  }
  actors.sort(([a], [b]) => a - b).forEach(([, draw]) => draw());
  for (const position of view.projectiles) {
    const [x, y] = point(position, 12);
    ellipse(ctx, x, y, 10, 7, '#ecb37066');
    ellipse(ctx, x, y, 5, 3, '#ffe0a2');
  }
}
