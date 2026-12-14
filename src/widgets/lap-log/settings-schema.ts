import {
  bool,
  choice,
  defineSettings,
  type SettingsOf,
} from '@shared/lib/widget-settings-dsl';
import {
  STAT_CHIP_PRESENTATIONS,
  ROW_PADDING,
  TIME_VISIBILITY,
} from '@shared/contracts/widget-choices';

export const LAP_LOG_SETTINGS = defineSettings('lapLog', {
  chipStyle: choice(STAT_CHIP_PRESENTATIONS, 'semantic', {
    label: 'common.barChipStyle',
  }),
  /**
   * The delta column drawn as a bar of the time lost to the best lap, the
   * delta written over it, instead of a chip.
   */
  /** The delta column; without it the widget is the lap and time columns alone. */
  showDelta: bool(true),
  paceLossBars: bool(false),
  /** How tall a lap row is — the tables' three steps; the mockup's is wide. */
  rowPadding: choice(ROW_PADDING, 'wide'),
  /** The BEST chip in the header. */
  bestLapChip: choice(TIME_VISIBILITY, 'always', {
    label: 'common.bestLapChip',
    description: 'lapLog.bestLapChipDesc',
  }),
  /** The AVG VALID footer. */
  averageFooter: choice(TIME_VISIBILITY, 'always'),
});

export type LapLogWidgetSettings = SettingsOf<typeof LAP_LOG_SETTINGS.shape>;
