import {
  bool,
  defineSettings,
  type SettingsOf,
} from '@shared/lib/widget-settings-dsl';

export const WEATHER_SETTINGS = defineSettings('weather', {
  showCompass: bool(true),
  showCompassRing: bool(true),
  showConditions: bool(true),
  showAirTemp: bool(true, {
    label: 'common.showAirTemp',
    description: 'weather.showAirTempDesc',
  }),
  showTrackTemp: bool(true, {
    label: 'common.showTrackTemp',
    description: 'weather.showTrackTempDesc',
  }),
  showWind: bool(true),
  showHumidity: bool(true),
  showForecast: bool(true),
  showTrackWetness: bool(true, {
    label: 'weather.showTrackWetness',
    description: 'weather.showTrackWetnessDesc',
  }),
  showTrackUsage: bool(true),
  showWindBearing: bool(true),
  /** Wide layout: compass and conditions on one row, stats and forecast below. */
  horizontal: bool(false),
});

export type WeatherWidgetSettings = SettingsOf<typeof WEATHER_SETTINGS.shape>;
