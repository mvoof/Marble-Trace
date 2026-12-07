export const HEADER_ANIMATION_MODES = ['auto', 'wave', 'holiday'] as const;
export type HeaderAnimationMode = (typeof HEADER_ANIMATION_MODES)[number];

export const HOLIDAY_LIGHT_MODES = [
  'wave',
  'alternate',
  'twinkle',
  'breathe',
] as const;
export type HolidayLightMode = (typeof HOLIDAY_LIGHT_MODES)[number];

export const DEFAULT_HOLIDAY_OPTIONS = {
  cursorTrail: true,
  lightMode: 'wave' as HolidayLightMode,
  coloredLights: false,
  ornaments: true,
  edgesOnly: false,
  snow: true,
};

export type HolidayOptions = typeof DEFAULT_HOLIDAY_OPTIONS;
