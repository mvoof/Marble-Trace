import { mountWinterSnow } from './winter-effects.js';
import { mountWinterBranches } from './winter-branches.js';
import { mountWinterCursor } from './winter-cursor.js';

const settings = document.querySelector('#winter-settings');
const branches = settings.querySelector('#winter-branches');
const snow = settings.querySelector('#winter-snow');
const cursor = settings.querySelector('#winter-cursor');
const cursorMotionHint = settings.querySelector('#winter-cursor-motion-hint');
const lightMode = settings.querySelector('#winter-light-mode');
const decorationStyle = settings.querySelector('#winter-decoration-style');
const placement = settings.querySelector('#winter-placement');
const coloredLights = settings.querySelector('#winter-colored-lights');
const headerSnow = settings.querySelector('#winter-header-snow');
const density = settings.querySelector('#winter-density');
const speed = settings.querySelector('#winter-speed');
const ranges = { density, speed };
const selects = { lightMode, decorationStyle, placement };
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');
const DAY_IN_DECEMBER = 1;
const LAST_DAY_IN_JANUARY = 15;
const STORAGE_KEY = 'mt-winter-settings';

let activeSeason;
let stopBranches;
let stopSnow;
let stopCursor;
let seasonTimer;

const refreshEffects = () => {
  const animate = !reduceMotion.matches;
  cursor.disabled = !animate;
  cursorMotionHint.hidden = animate;

  stopBranches?.();
  stopSnow?.();
  stopCursor?.();
  stopBranches = undefined;
  stopSnow = undefined;
  stopCursor = undefined;

  if (activeSeason === undefined) {
    return;
  }

  if (branches.checked) {
    stopBranches = mountWinterBranches({
      animate,
      speed: speed.valueAsNumber / 100,
      options: {
        lightMode: lightMode.value,
        ornaments: decorationStyle.value === 'ornaments',
        edgesOnly: placement.value === 'edges',
        coloredLights: coloredLights.checked,
        snow: headerSnow.checked,
      },
    });
  }

  if (snow.checked) {
    stopSnow = mountWinterSnow({
      animate,
      density: density.valueAsNumber / 100,
    });
  }

  if (cursor.checked && animate) {
    stopCursor = mountWinterCursor();
  }
};

const refreshSeason = () => {
  clearTimeout(seasonTimer);

  const now = new Date();
  const year = now.getFullYear();
  const december = new Date(year, 11, DAY_IN_DECEMBER);
  const endOfSeason = new Date(year, 0, LAST_DAY_IN_JANUARY + 1);
  const season =
    now >= december ? year : now < endOfSeason ? year - 1 : undefined;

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

    branches.checked = saved?.branches ?? saved?.garland ?? defaults;
    snow.checked = saved?.snow ?? defaults;
    cursor.checked = saved?.cursor ?? true;
    coloredLights.checked =
      saved?.coloredLights ?? coloredLights.defaultChecked;
    headerSnow.checked = saved?.headerSnow ?? headerSnow.defaultChecked;

    for (const [name, control] of Object.entries(ranges)) {
      control.value = saved?.[name] ?? control.defaultValue;
    }

    for (const [name, control] of Object.entries(selects)) {
      const option = Array.from(control.options).find(
        (option) => option.value === saved?.[name]
      );
      control.selectedIndex = option?.index ?? 0;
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
        branches: branches.checked,
        snow: snow.checked,
        cursor: cursor.checked,
        lightMode: lightMode.value,
        decorationStyle: decorationStyle.value,
        placement: placement.value,
        coloredLights: coloredLights.checked,
        headerSnow: headerSnow.checked,
        density: density.value,
        speed: speed.value,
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
