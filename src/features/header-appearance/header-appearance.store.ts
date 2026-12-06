import { makeAutoObservable } from 'mobx';

const SEASONAL_PREFERENCE = 'marble-trace:seasonal-header';
const HOLIDAY_OPTIONS = 'marble-trace:holiday-options';
const DECEMBER = 11;
const JANUARY = 0;
const LAST_SEASON_DAY = 15;
const DATE_CHECK_INTERVAL = 60_000;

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
  seasonalAnimationEnabled: boolean;
  holidayOptions: HolidayOptions;
  private holidaySeason = isHolidaySeason(new Date());

  constructor() {
    const preferences = globalThis.window?.localStorage;
    this.seasonalAnimationEnabled =
      preferences?.getItem(SEASONAL_PREFERENCE) !== 'false';
    this.holidayOptions = readHolidayOptions(
      preferences?.getItem(HOLIDAY_OPTIONS)
    );
    makeAutoObservable(this);
  }

  get showGarland() {
    return this.seasonalAnimationEnabled && this.holidaySeason;
  }

  setSeasonalAnimation = (enabled: boolean) => {
    globalThis.window?.localStorage?.setItem(
      SEASONAL_PREFERENCE,
      String(enabled)
    );
    this.seasonalAnimationEnabled = enabled;
  };

  updateHolidayOptions = (patch: Partial<HolidayOptions>) => {
    const options = { ...this.holidayOptions, ...patch };
    globalThis.window?.localStorage?.setItem(
      HOLIDAY_OPTIONS,
      JSON.stringify(options)
    );
    this.holidayOptions = options;
  };

  refreshDate = () => {
    this.holidaySeason = isHolidaySeason(new Date());
  };

  watchDate = () => {
    this.refreshDate();
    const timer = window.setInterval(this.refreshDate, DATE_CHECK_INTERVAL);

    window.addEventListener('focus', this.refreshDate);

    return () => {
      window.clearInterval(timer);
      window.removeEventListener('focus', this.refreshDate);
    };
  };
}
