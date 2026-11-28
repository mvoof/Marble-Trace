import type { WidgetManifest } from '@shared/contracts/widget-settings';
import {
  COMMON_WIDGET_DEFAULTS,
  PANEL_APPEARANCE_DEFAULTS,
} from '@widgets/widget-manifest';
import { SAFE_REJOIN_SETTINGS } from './settings-schema';

const DESIGN_WIDTH = 154;
const DESIGN_HEIGHT = 48;

export const SAFE_REJOIN_MANIFEST: WidgetManifest = {
  id: 'safe-rejoin',
  label: 'Safe Rejoin',
  description:
    'Approaching traffic and a rejoin cue after a spin or off-track.',
  designWidth: DESIGN_WIDTH,
  designHeight: DESIGN_HEIGHT,
  requiredCapabilities: ['playerDynamics', 'relative'],
  telemetryEvents: ['carDynamics', 'relative'],
  previewBaseline: false,
  previewScenarios: ['safe-rejoin-hold', 'safe-rejoin-clear'],
  userSettings: {
    enabled: false,
    x: 700,
    y: 550,
    currentWidth: DESIGN_WIDTH,
    currentHeight: DESIGN_HEIGHT,
    ...COMMON_WIDGET_DEFAULTS,
    ...PANEL_APPEARANCE_DEFAULTS,
    ...SAFE_REJOIN_SETTINGS.defaults,
  },
  settingsSchema: SAFE_REJOIN_SETTINGS,
};
