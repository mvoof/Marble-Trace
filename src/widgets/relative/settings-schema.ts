import { SESSION_BAR_SETTINGS } from '@entities/session/session-bar-settings';
import {
  LIC_BADGE_STYLE,
  QUALIFYING_VISIBILITY,
  ROW_PADDING,
} from '@shared/contracts/widget-choices';
import {
  bool,
  choice,
  color,
  defineSettings,
  num,
  order,
  type SettingsOf,
} from '@shared/lib/widget-settings-dsl';
import {
  DEFAULT_PLAYER_ACCENT_COLOR,
  DEFAULT_PLAYER_ROW_COLOR,
} from '@widgets/widget-manifest';
import {
  NAME_COLUMN_DEFAULT_PX,
  NAME_COLUMN_MAX_PX,
  NAME_COLUMN_MIN_PX,
} from './relative-utils';
import { RELATIVE_COLUMNS } from './relative-columns';

/**
 * The settings that change the table's width: each one re-measures it, so
 * this list is also what `resolveLayoutChange` watches.
 */
const COLUMNS = {
  /**
   * Width of the driver-name column in design px (before `--wfs`). The column is
   * fixed rather than elastic so the table's total width is the sum of its
   * visible columns: narrowing the name narrows the widget instead of shrinking
   * the text, which dragging the widget's edge would do.
   */
  nameColumnWidth: num(
    NAME_COLUMN_DEFAULT_PX,
    { min: NAME_COLUMN_MIN_PX, max: NAME_COLUMN_MAX_PX, step: 5 },
    { label: 'common.nameColumnWidth' }
  ),
  /** The always-there columns, each with its own switch since the redesign. */
  showPosition: bool(true, { label: 'common.showPosition' }),
  showDriverName: bool(true, { label: 'common.showDriverName' }),
  showGap: bool(true),
  /** Car number badge, in its own column right after the position. */
  showCarNumber: bool(true),
  showLicBadge: bool(true, {
    label: 'common.showLicBadge',
    description: 'relative.showLicBadgeDesc',
  }),
  /** Keep the class letter in the SR badge ("A 4.99") or the rating alone ("4.99"). */
  showLicenseLetter: bool(true, {
    label: 'common.showLicenseLetter',
    description: 'relative.showLicenseLetterDesc',
  }),
  /**
   * Keep the safety rating beside the class letter ("A 4.99"), or show the
   * letter alone ("A"). Without the letter the rating always shows.
   */
  showSafetyRatingValue: bool(true, {
    label: 'common.showSafetyRatingValue',
    description: 'relative.showSafetyRatingValueDesc',
  }),
  licBadgeStyle: choice(LIC_BADGE_STYLE, 'badge', {
    label: 'common.licBadgeStyle',
  }),
  showIRating: bool(true, { label: 'common.showIRating' }),
  /** Round the iRating to a thousand ("9.9k") or spell it out ("9873"), which widens the column. */
  abbreviateIRating: bool(true, {
    label: 'common.abbreviateIRating',
    description: 'relative.abbreviateIRatingDesc',
  }),
  /** The iRating on its white chip, or as a plain white number. */
  showIRatingChip: bool(true, { label: 'common.showIRatingChip' }),
  /** Driver's profile country flag, in its own column before the name. */
  showCountryFlag: bool(false, {
    label: 'common.showCountryFlag',
    description: 'relative.showCountryFlagDesc',
  }),
  showSpeed: bool(false, { label: 'common.showSpeed' }),
  showSpeedUnits: bool(true),
  /** Meters or feet along the track to each car, after the gap. */
  showDistance: bool(false),
  showTire: bool(false),
} as const;

export const RELATIVE_COLUMN_KEYS = Object.keys(COLUMNS) as Array<
  keyof typeof COLUMNS
>;

export const RELATIVE_SETTINGS = defineSettings('relative', {
  ...SESSION_BAR_SETTINGS.shape,
  /**
   * Source of the position number in the leftmost column. Row order is always by
   * gap on track — that is what the widget is for — so this affects the number only.
   */
  useLivePositions: bool(true, {
    label: 'common.useLivePositions',
    description: 'relative.useLivePositionsDesc',
  }),
  /** Alone on track the strip holds only stale garage entries. */
  qualifyingVisibility: choice(QUALIFYING_VISIBILITY, 'auto', {
    label: 'common.qualifyingVisibilityOtherDrivers',
    description: 'relative.qualifyingVisibilityDesc',
  }),
  rowPadding: choice(ROW_PADDING, 'narrow', { label: 'common.rowPadding' }),
  ...COLUMNS,
  /**
   * The order the strip draws its columns in, left to right — hidden ones
   * keep their place for when they are switched back on. Order never changes
   * the strip's width, so it is not among the columns above.
   */
  columnOrder: order(RELATIVE_COLUMNS),
  showPitIndicator: bool(true, { label: 'common.showPitIndicator' }),
  /** Mic beside the driver on the radio, in the channel's colour. */
  showRadioMark: bool(true, { label: 'common.showRadioMark' }),
  abbreviateNames: bool(true),
  lapStatusColors: choice(['raceOnly', 'allSessions', 'off'], 'raceOnly'),
  showDriverFlags: bool(true, {
    label: 'common.showDriverFlags',
    description: 'relative.showDriverFlagsDesc',
  }),
  /** Highlight color for the player's own row. */
  playerRowColor: color(DEFAULT_PLAYER_ROW_COLOR, {
    label: 'common.playerRowColor',
  }),
  /** Color of the player's position number. */
  playerAccentColor: color(DEFAULT_PLAYER_ACCENT_COLOR, {
    label: 'common.playerAccentColor',
  }),
  /** Keeps showing the safety car row while it is parked in its pit stall. */
  paceCarShowInPits: bool(false, { label: 'common.paceCarShowInPits' }),
});

export type RelativeWidgetSettings = SettingsOf<typeof RELATIVE_SETTINGS.shape>;
