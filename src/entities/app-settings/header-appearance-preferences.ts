export const LEGACY_SEASONAL_HEADER_KEY = 'marble-trace:seasonal-header';
export const HEADER_ANIMATION_MODE_KEY = 'marble-trace:header-animation-mode';
export const HOLIDAY_OPTIONS_KEY = 'marble-trace:holiday-options';

export const clearHeaderAppearancePreferences = () => {
  const preferences = globalThis.window?.localStorage;

  preferences?.removeItem(LEGACY_SEASONAL_HEADER_KEY);
  preferences?.removeItem(HEADER_ANIMATION_MODE_KEY);
  preferences?.removeItem(HOLIDAY_OPTIONS_KEY);
};
