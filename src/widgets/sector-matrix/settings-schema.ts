import {
  bool,
  choice,
  defineSettings,
  type SettingsOf,
} from '@shared/lib/widget-settings-dsl';
import {
  STAT_CHIP_PRESENTATIONS,
  TIME_VISIBILITY,
} from '@shared/contracts/widget-choices';

export const SECTOR_MATRIX_SETTINGS = defineSettings('sectorMatrix', {
  chipStyle: choice(STAT_CHIP_PRESENTATIONS, 'semantic', {
    label: 'common.barChipStyle',
  }),
  /** The PRED chip in the header. */
  predictedLap: choice(TIME_VISIBILITY, 'always'),
  /** The band of sector segments, the lap percent and the sector counter. */
  showProgress: bool(true),
  showSectors: bool(true),
  /** The LAST chip in the footer. */
  lastLapChip: choice(TIME_VISIBILITY, 'always'),
  /** The BEST chip in the footer. */
  bestLapChip: choice(TIME_VISIBILITY, 'always', {
    label: 'common.bestLapChip',
    description: 'sectorMatrix.bestLapChipDesc',
  }),
});

export type SectorMatrixWidgetSettings = SettingsOf<
  typeof SECTOR_MATRIX_SETTINGS.shape
>;
