import { mountWinterEffects } from './winter-effects.js';

const settings = document.querySelector('#winter-settings');
const garland = settings.querySelector('#winter-garland');
const snow = settings.querySelector('#winter-snow');
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');
const DAY_IN_DECEMBER = 1;
const DAY_IN_JANUARY = 15;

let activeSeason;
let stopEffects;
let seasonTimer;

const refreshEffects = () => {
  stopEffects?.();
  stopEffects = undefined;

  if (activeSeason && (garland.checked || snow.checked)) {
    stopEffects = mountWinterEffects({
      garland: garland.checked,
      snow: snow.checked,
      animate: !reduceMotion.matches,
    });
  }
};

const refreshSeason = () => {
  clearTimeout(seasonTimer);

  const now = new Date();
  const year = now.getFullYear();
  const december = new Date(year, 11, DAY_IN_DECEMBER);
  const january = new Date(year, 0, DAY_IN_JANUARY);
  const season = now >= december ? year : now < january ? year - 1 : undefined;

  if (activeSeason !== season) {
    activeSeason = season;
    settings.hidden = season === undefined;
    settings.open = false;

    const defaults = !reduceMotion.matches;
    garland.checked = defaults;
    snow.checked = defaults;

    if (season !== undefined) {
      try {
        const saved = JSON.parse(localStorage.getItem('mt-winter-' + season));
        garland.checked = saved?.garland ?? defaults;
        snow.checked = saved?.snow ?? defaults;
      } catch {
        // Preferences still work for this visit when storage is unavailable.
      }
    }

    refreshEffects();
  }

  const nextMidnight = new Date(year, now.getMonth(), now.getDate() + 1);
  seasonTimer = setTimeout(refreshSeason, nextMidnight - now);
};

settings.addEventListener('change', () => {
  try {
    localStorage.setItem(
      'mt-winter-' + activeSeason,
      JSON.stringify({ garland: garland.checked, snow: snow.checked })
    );
  } catch {
    // The switches still take effect below.
  }

  refreshEffects();
});
reduceMotion.addEventListener('change', refreshEffects);
document.addEventListener('visibilitychange', refreshSeason);
refreshSeason();
