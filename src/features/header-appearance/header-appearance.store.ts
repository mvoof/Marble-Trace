import { makeAutoObservable } from 'mobx';
import {
  HEADER_ANIMATION_MODE_KEY,
  HOLIDAY_OPTIONS_KEY,
  LEGACY_SEASONAL_HEADER_KEY,
} from '@entities/app-settings/header-appearance-preferences';

const DECEMBER = 11;
const JANUARY = 0;
const LAST_SEASON_DAY = 15;

export const HEADER_ANIMATION_MODES = ['auto', 'wave', 'holiday'] as const;
export type HeaderAnimationMode = (typeof HEADER_ANIMATION_MODES)[number];

export const HOLIDAY_LIGHT_MODES = [
  'wave',
  'alternate',
  'twinkle',
  'breathe',
] as const;
export type HolidayLightMode = (typeof HOLIDAY_LIGHT_MODES)[number];

export type HolidayOptions = {
  cursorTrail: boolean;
  lightMode: HolidayLightMode;
  coloredLights: boolean;
  ornaments: boolean;
  edgesOnly: boolean;
  snow: boolean;
};

const DEFAULT_OPTIONS: HolidayOptions = {
  cursorTrail: true,
  lightMode: 'wave',
  coloredLights: false,
  ornaments: true,
  edgesOnly: false,
  snow: true,
};

const readHolidayOptions = (
  settings: string | null | undefined
): HolidayOptions => {
  if (!settings) {
    return { ...DEFAULT_OPTIONS };
  }

  try {
    const saved: Partial<HolidayOptions> | null = JSON.parse(settings);

    return {
      cursorTrail: saved?.cursorTrail !== false,
      lightMode:
        HOLIDAY_LIGHT_MODES.find((mode) => mode === saved?.lightMode) ??
        DEFAULT_OPTIONS.lightMode,
      coloredLights: saved?.coloredLights === true,
      ornaments: saved?.ornaments !== false,
      edgesOnly: saved?.edgesOnly === true,
      snow: saved?.snow !== false,
    };
  } catch {
    return { ...DEFAULT_OPTIONS };
  }
};

const isHolidaySeason = (date: Date) => {
  const month = date.getMonth();

  return (
    month === DECEMBER ||
    (month === JANUARY && date.getDate() <= LAST_SEASON_DAY)
  );
};

export class HeaderAppearanceStore {
  mode: HeaderAnimationMode;
  holidayOptions: HolidayOptions;
  private holidaySeason = isHolidaySeason(new Date());

  constructor(
    private readonly settings: {
      readonly appSettings: { readonly headerAnimation: boolean };
    }
  ) {
    const preferences = globalThis.window?.localStorage;
    const savedMode = preferences?.getItem(HEADER_ANIMATION_MODE_KEY);
    this.mode =
      HEADER_ANIMATION_MODES.find((mode) => mode === savedMode) ??
      (preferences?.getItem(LEGACY_SEASONAL_HEADER_KEY) === 'false'
        ? 'wave'
        : 'auto');
    this.holidayOptions = readHolidayOptions(
      preferences?.getItem(HOLIDAY_OPTIONS_KEY)
    );
    makeAutoObservable<this, 'settings'>(this, { settings: false });
  }

  get animation(): 'off' | 'wave' | 'holiday' {
    if (!this.settings.appSettings.headerAnimation) {
      return 'off';
    }

    if (this.mode === 'auto') {
      return this.holidaySeason ? 'holiday' : 'wave';
    }

    return this.mode;
  }

  setMode = (mode: HeaderAnimationMode) => {
    globalThis.window?.localStorage?.setItem(HEADER_ANIMATION_MODE_KEY, mode);
    this.mode = mode;
  };

  updateHolidayOptions = (patch: Partial<HolidayOptions>) => {
    const options = { ...this.holidayOptions, ...patch };
    globalThis.window?.localStorage?.setItem(
      HOLIDAY_OPTIONS_KEY,
      JSON.stringify(options)
    );
    this.holidayOptions = options;
  };

  refreshDate = (date = new Date()) => {
    this.holidaySeason = isHolidaySeason(date);
  };

  watchDate = () => {
    let timer: number | undefined;

    const refreshAtMidnight = () => {
      window.clearTimeout(timer);
      const now = new Date();
      this.refreshDate(now);
      const midnight = new Date(
        now.getFullYear(),
        now.getMonth(),
        now.getDate() + 1
      );
      timer = window.setTimeout(
        refreshAtMidnight,
        midnight.getTime() - now.getTime()
      );
    };

    refreshAtMidnight();
    window.addEventListener('focus', refreshAtMidnight);

    return () => {
      window.clearTimeout(timer);
      window.removeEventListener('focus', refreshAtMidnight);
    };
  };
}
