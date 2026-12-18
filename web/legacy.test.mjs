import assert from 'node:assert/strict';
import {beforeEach, test} from 'node:test';
import {loadLegacy, purchaseBoon, recordRun} from './legacy.mjs';

let storage;

beforeEach(() => {
  storage = new Map();
  globalThis.localStorage = {
    getItem: key => storage.get(key) ?? null,
    setItem: (key, value) => storage.set(key, value),
  };
});

test('earned Embers buy a boon once and the unlock survives a reload', async () => {
  const startingLegacy = loadLegacy();
  assert.deepEqual(await purchaseBoon(startingLegacy, 1), startingLegacy);

  const {legacy, earned} = await recordRun(startingLegacy, {depth: 4, kills: 12, victory: false});
  assert.equal(earned, 18);

  const purchased = await purchaseBoon(legacy, 1);
  assert.deepEqual(loadLegacy(), {bestDepth: 4, wins: 0, embers: 3, unlocked: [0, 1]});
  assert.deepEqual(await purchaseBoon(purchased, 1), purchased);
});

test('a victory awards bonus Embers and a later defeat preserves the record', async () => {
  const victory = await recordRun(loadLegacy(), {depth: 7, kills: 18, victory: true});
  assert.equal(victory.earned, 42);
  await recordRun(victory.legacy, {depth: 1, kills: 0, victory: false});

  assert.deepEqual(loadLegacy(), {bestDepth: 7, wins: 1, embers: 42, unlocked: [0]});
});

test('a malformed save starts a fresh profile', async () => {
  await recordRun(loadLegacy(), {depth: 1, kills: 1, victory: false});
  for (const key of storage.keys()) storage.set(key, '{');

  assert.deepEqual(loadLegacy(), {bestDepth: 0, wins: 0, embers: 0, unlocked: [0]});
});

test('blocked storage keeps earned progress for the current page', async () => {
  const first = await recordRun(loadLegacy(), {depth: 1, kills: 1, victory: false});
  globalThis.localStorage.setItem = () => {
    throw new DOMException('Storage full', 'QuotaExceededError');
  };

  const second = await recordRun(first.legacy, {depth: 1, kills: 1, victory: false});
  const third = await recordRun(second.legacy, {depth: 1, kills: 1, victory: false});
  assert.equal(third.legacy.embers, 3);
});

test('two tabs starting from the same profile retain both runs', async () => {
  const profile = loadLegacy();
  await Promise.all([
    recordRun(profile, {depth: 7, kills: 18, victory: true}),
    recordRun(profile, {depth: 4, kills: 7, victory: false}),
  ]);
  assert.deepEqual(loadLegacy(), {bestDepth: 7, wins: 1, embers: 55, unlocked: [0]});
});
