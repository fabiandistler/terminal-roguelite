const storageKey = 'hollow-crown.legacy.v1';
let unsavedProfile;

export const boons = [
  {id: 0, label: 'Unbound', description: 'Enter with your original clay body.', cost: 0},
  {id: 1, label: 'Kiln Heart', description: 'Start with 20 extra integrity.', cost: 15},
  {id: 2, label: 'Iron Oath', description: 'Deal more melee and ranged damage from the start.', cost: 25},
  {id: 3, label: 'Cinderstep', description: 'Recover your dodge sooner.', cost: 35},
];

export function loadLegacy() {
  return readLegacy({embers: 0, unlocked: [0], wins: 0, bestDepth: 0});
}

export async function recordRun(legacy, {depth, kills, victory}) {
  const reached = count(depth);
  const earned = count(kills) + Math.max(0, reached - 1) * 2 + (victory ? 12 : 0);
  const updated = await updateLegacy(legacy, current => ({
    ...current,
    embers: current.embers + earned,
    wins: current.wins + Number(victory),
    bestDepth: Math.max(current.bestDepth, reached),
  }));
  return {legacy: updated, earned};
}

export async function purchaseBoon(legacy, id) {
  const boon = boons.find(option => option.id === id);
  return updateLegacy(legacy, current => {
    if (!boon || current.unlocked.includes(id) || current.embers < boon.cost) return current;
    return {
      ...current,
      embers: current.embers - boon.cost,
      unlocked: [...current.unlocked, id],
    };
  });
}

function readLegacy(fallback) {
  let saved;
  try {
    saved = JSON.parse(localStorage.getItem(storageKey));
  } catch (error) {
    if (!(error instanceof SyntaxError) && error.name !== 'SecurityError') throw error;
  }
  if (!saved) return fallback;
  const unlocked = boons
    .filter(boon => boon.id === 0 || (Array.isArray(saved.unlocked) && saved.unlocked.includes(boon.id)))
    .map(boon => boon.id);
  return {embers: count(saved.embers), unlocked, wins: count(saved.wins), bestDepth: count(saved.bestDepth)};
}

function updateLegacy(fallback, change) {
  const update = () => {
    const current = fallback === unsavedProfile ? fallback : readLegacy(fallback);
    const updated = change(current);
    if (updated !== current) saveLegacy(updated);
    return updated;
  };
  return globalThis.navigator?.locks ? navigator.locks.request(storageKey, update) : update();
}

function count(value) {
  return Number.isSafeInteger(value) && value >= 0 ? value : 0;
}

function saveLegacy(legacy) {
  try {
    localStorage.setItem(storageKey, JSON.stringify(legacy));
    unsavedProfile = undefined;
  } catch (error) {
    if (error.name !== 'SecurityError' && error.name !== 'QuotaExceededError') throw error;
    unsavedProfile = legacy;
  }
}
