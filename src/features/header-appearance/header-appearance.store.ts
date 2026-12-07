import { makeAutoObservable } from 'mobx';
import type { AppSettingsStore } from '@entities/app-settings/app-settings.store';
import type {
  HeaderAnimationMode,
  HolidayOptions,
} from '@entities/app-settings/header-appearance-preferences';

const DECEMBER = 11;
const JANUARY = 0;
const LAST_SEASON_DAY = 15;

const isHolidaySeason = (date: Date) => {
  const month = date.getMonth();

  return (
    month === DECEMBER ||
    (month === JANUARY && date.getDate() <= LAST_SEASON_DAY)
  );
};

export class HeaderAppearanceStore {
  private holidaySeason = isHolidaySeason(new Date());

  constructor(
    private readonly settings: Pick<AppSettingsStore, 'appSettings' | 'update'>
  ) {
    makeAutoObservable<this, 'settings'>(this, { settings: false });
  }

  get mode(): HeaderAnimationMode {
    return this.settings.appSettings.headerAnimationMode;
  }

  get holidayOptions(): HolidayOptions {
    return this.settings.appSettings.holidayOptions;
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
    this.settings.update({ headerAnimationMode: mode });
  };

  updateHolidayOptions = (patch: Partial<HolidayOptions>) => {
    this.settings.update({
      holidayOptions: { ...this.holidayOptions, ...patch },
    });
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
