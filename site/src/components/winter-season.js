import { mountWinterEffects } from './winter-effects.js';

const settings = document.querySelector('#winter-settings');
const garland = settings.querySelector('#winter-garland');
const snow = settings.querySelector('#winter-snow');
const brightness = settings.querySelector('#winter-brightness');
const density = settings.querySelector('#winter-density');
const color = settings.querySelector('#winter-color');
const mode = settings.querySelector('#winter-mode');
const speed = settings.querySelector('#winter-speed');
const length = settings.querySelector('#winter-length');
const ranges = { brightness, density, speed, length };
const selects = { color, mode };
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');
const DAY_IN_DECEMBER = 1;
const DAY_IN_JANUARY = 15;
const STORAGE_KEY = 'mt-winter-settings';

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
      brightness: brightness.valueAsNumber / 100,
      density: density.valueAsNumber / 100,
      color: color.value,
      mode: mode.value,
      speed: speed.valueAsNumber / 100,
      length: length.valueAsNumber / 100,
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
    let saved;
    if (season !== undefined) {
      try {
        const previousKey = 'mt-winter-' + season;
        const stored = localStorage.getItem(STORAGE_KEY);
        const previous =
          stored === null ? localStorage.getItem(previousKey) : null;
        saved = JSON.parse(stored ?? previous);

        if (previous !== null) {
          localStorage.setItem(STORAGE_KEY, previous);
        }

        if (stored !== null || previous !== null) {
          localStorage.removeItem(previousKey);
        }
      } catch {
        // Preferences still work for this visit when storage is unavailable.
      }
    }

    garland.checked = saved?.garland ?? defaults;
    snow.checked = saved?.snow ?? defaults;

    for (const [name, control] of Object.entries(ranges)) {
      control.value = saved?.[name] ?? control.defaultValue;
    }

    for (const [name, control] of Object.entries(selects)) {
      const options = Array.from(control.options);
      control.value = (
        options.find((option) => option.value === saved?.[name]) ??
        options.find((option) => option.defaultSelected)
      ).value;
    }

    refreshEffects();
  }

  const nextMidnight = new Date(year, now.getMonth(), now.getDate() + 1);
  seasonTimer = setTimeout(refreshSeason, nextMidnight - now);
};

settings.addEventListener('change', () => {
  try {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({
        garland: garland.checked,
        snow: snow.checked,
        brightness: brightness.value,
        density: density.value,
        color: color.value,
        mode: mode.value,
        speed: speed.value,
        length: length.value,
      })
    );
  } catch {
    // The switches still take effect below.
  }

  refreshEffects();
});
reduceMotion.addEventListener('change', refreshEffects);
document.addEventListener('visibilitychange', refreshSeason);
refreshSeason();
