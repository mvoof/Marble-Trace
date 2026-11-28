import {
  bool,
  defineSettings,
  num,
  type SettingsOf,
} from '@shared/lib/widget-settings-dsl';

export const SAFE_REJOIN_SETTINGS = defineSettings('safeRejoin', {
  minimumGapS: num(2, { min: 1, max: 5, step: 0.5 }),
  showTimer: bool(true),
});

export type SafeRejoinWidgetSettings = SettingsOf<
  typeof SAFE_REJOIN_SETTINGS.shape
>;
