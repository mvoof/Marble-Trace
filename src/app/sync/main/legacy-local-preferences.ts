import {
  DEFAULT_APP_SETTINGS,
  SESSION_KINDS,
  SESSION_PERIODS,
  type AppSettings,
} from '@entities/app-settings/app-settings.store';
import {
  HEADER_ANIMATION_MODES,
  HOLIDAY_LIGHT_MODES,
} from '@entities/app-settings/header-appearance-preferences';
import { LEGACY_LOCAL_KEYS } from '@entities/app-settings/local-preference-keys';
import { isPlainObject } from '@shared/lib/deep-merge';

const readObject = (value: string | null): Record<string, unknown> => {
  try {
    const parsed: unknown = JSON.parse(value ?? 'null');
    return isPlainObject(parsed) ? parsed : {};
  } catch {
    return {};
  }
};

const readBoolean = (value: string | null): boolean | undefined => {
  if (value === 'true' || value === 'false') {
    return value === 'true';
  }

  return undefined;
};

export const readLegacyLocalPreferences = (): Partial<AppSettings> => {
  try {
    const storage = globalThis.window?.localStorage;

    if (!storage) {
      return {};
    }

    const keys = LEGACY_LOCAL_KEYS;
    const mode = storage.getItem(keys.headerMode);
    const holiday = readObject(storage.getItem(keys.holidayOptions));
    const filters = readObject(storage.getItem(keys.sessionsFilters));
    const holidayDefaults = DEFAULT_APP_SETTINGS.holidayOptions;
    const filterDefaults = DEFAULT_APP_SETTINGS.statsSessionFilters;
    const legacyKinds = filters.kinds;

    return {
      headerAnimationMode:
        HEADER_ANIMATION_MODES.find((option) => option === mode) ??
        (storage.getItem(keys.seasonalHeader) === 'false' ? 'wave' : 'auto'),
      holidayOptions: {
        cursorTrail: holiday.cursorTrail !== false,
        lightMode:
          HOLIDAY_LIGHT_MODES.find((option) => option === holiday.lightMode) ??
          holidayDefaults.lightMode,
        coloredLights: holiday.coloredLights === true,
        ornaments: holiday.ornaments !== false,
        edgesOnly: holiday.edgesOnly === true,
        snow: holiday.snow !== false,
      },
      analysisAutoOpenCurrentRecording:
        readBoolean(storage.getItem(keys.analysisAutoOpen)) ??
        DEFAULT_APP_SETTINGS.analysisAutoOpenCurrentRecording,
      statsHomeWithBots:
        readBoolean(storage.getItem(keys.homeWithBots)) ??
        DEFAULT_APP_SETTINGS.statsHomeWithBots,
      statsSessionFilters: {
        period:
          SESSION_PERIODS.find((period) => period === filters.period) ??
          filterDefaults.period,
        kinds: Array.isArray(legacyKinds)
          ? SESSION_KINDS.filter((kind) => legacyKinds.includes(kind))
          : [...filterDefaults.kinds],
        withBots: filters.withBots !== false,
      },
    };
  } catch (error) {
    console.warn('Legacy local preferences could not be read', error);
    return {};
  }
};
