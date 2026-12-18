import type { Meta, StoryObj } from '@storybook/react-vite';

import { mockCarStatus } from '@features/preview/mocks/engine';
import { mockPitTarget } from '@features/preview/mocks/pit';
import {
  SAMPLE_PIT_EXIT_PCT,
  SAMPLE_PIT_IN_PCT,
} from '@features/preview/sample-track';
import { PitLineWidget } from './PitLineWidget';
import { PIT_LINE_MANIFEST } from './manifest';
import {
  defineWidgetStories,
  previewScenario,
} from '@/storybook/define-widget-stories';
import type { PitLineWidgetSettings } from './settings-schema';

interface StoryArgs extends Partial<
  Pick<PitLineWidgetSettings, 'showLimiterPlate'>
> {
  /**
   * Where the car is in the lane and what it is doing there. Left undefined —
   * which is what a story naming a scenario does — the scenario's own lane is
   * kept, so a knob states a difference rather than replacing it.
   */
  speedMs?: number;
  longAccelMs2?: number;
  onPitRoad?: boolean;
  distToBoxM?: number;
  /** Which leg is being driven — into the box, or out of it towards the exit. */
  leavingBox?: boolean;
}

const { currentWidth: SHIPPED_WIDTH, currentHeight: SHIPPED_HEIGHT } =
  PIT_LINE_MANIFEST.userSettings;

// The shipped size, scaled the way the overlay scales it: the frame is
// narrower than the design width, and without `--wfs` the numbers keep their
// design size and run out of the columns. The limit plate hangs above the
// frame, as `overflowVisible` lets it in the overlay.
const WIDGET_SIZE = {
  width: SHIPPED_WIDTH,
  height: SHIPPED_HEIGHT,
  overflow: 'visible',
  scale: SHIPPED_WIDTH / PIT_LINE_MANIFEST.designWidth,
};

// The sample track's pit lane wraps the start/finish line, so the span and the
// stall's place in it are measured the long way round.
const LANE_SPAN_PCT = (SAMPLE_PIT_EXIT_PCT + 1 - SAMPLE_PIT_IN_PCT) % 1;

// The rail reads the lane the same way the overlay does: progress along the
// lane, not a bar filled to match the distance.
const seedPitTarget = (
  { laneLengthM, boxLanePct }: { laneLengthM: number; boxLanePct: number },
  args: StoryArgs
) => {
  // Further back than the entry line there is no lane left to stand on, so the
  // control is capped there instead of showing a distance the progress below
  // has already clamped away.
  const distM = Math.min(args.distToBoxM ?? 0, boxLanePct * laneLengthM);

  // Out of the box the sim counts down to the exit line instead, and the car is
  // already past the stall.
  if (args.leavingBox) {
    return mockPitTarget({
      distM,
      target: 'pitExit',
      laneProgressPct: 1 - distM / ((1 - boxLanePct) * laneLengthM),
    });
  }

  return mockPitTarget({
    distM,
    target: 'pitbox',
    laneProgressPct: boxLanePct - distM / laneLengthM,
  });
};

const meta: Meta<StoryArgs> = {
  title: 'Widgets/PitLineWidget',
  ...defineWidgetStories<StoryArgs>({
    widget: PitLineWidget,
    size: WIDGET_SIZE,
    seedSnapshot: true,
    seed: (store, args) => {
      const sessionInfo = store.session.sessionInfo;

      if (args.onPitRoad !== undefined) {
        store.player.updateCarStatus(
          mockCarStatus({
            ...store.player.carStatus,
            on_pit_road: args.onPitRoad,
          })
        );
      }

      // Patched rather than rebuilt: every story here has a scenario under it,
      // and what a knob states is a difference from the lap that scenario put
      // the car on, not a car of its own.
      const dynamics = store.player.carDynamics;

      if (dynamics) {
        store.player.updateCarDynamics({
          ...dynamics,
          speed: args.speedMs ?? dynamics.speed,
          long_accel: args.longAccelMs2 ?? dynamics.long_accel,
        });
      }

      if (sessionInfo && args.distToBoxM !== undefined) {
        const laneLengthM = LANE_SPAN_PCT * sessionInfo.trackLengthM;

        const boxLanePct =
          (((sessionInfo.driverPitTrkPct ?? 0) - SAMPLE_PIT_IN_PCT + 1) % 1) /
          LANE_SPAN_PCT;

        store.player.updatePitTarget(
          seedPitTarget({ laneLengthM, boxLanePct }, args)
        );
      }

      store.liveWidgets.updateUserSettings('pit-line', {
        ...store.liveWidgets.getSettings<PitLineWidgetSettings>('pit-line'),
        alwaysVisible: true,
      });
    },
    argTypes: {
      speedMs: { control: { type: 'range', min: 0, max: 30, step: 0.5 } },
      distToBoxM: { control: { type: 'range', min: 0, max: 350, step: 5 } },
    },
  }),
};

export default meta;
type Story = StoryObj<StoryArgs>;

// Just through the entry line with the limiter still off: the lane bar starts
// filling and the box is most of a lane away.
export const OnTheWayIn: Story = {
  parameters: previewScenario('pit-lane'),
};

export const OverPitLimit: Story = {
  parameters: previewScenario('pit-over-limit'),
};

// Closing on the stall under the limiter — the box countdown is inside the cue
// distance, which is when it turns green.
export const BrakeForBox: Story = {
  parameters: previewScenario('pit-limiter'),
};

export const SeparateLimiterPlate: Story = {
  parameters: previewScenario('pit-limiter'),
  args: { showLimiterPlate: true },
};

export const LiftOffAhead: Story = {
  parameters: previewScenario('pit-lane'),
  args: { speedMs: 17, longAccelMs2: 4 },
};

// The stall is behind the car, so the column measures the leg that is left —
// box to pit exit — and the label reads the direction it runs in.
export const LeavingBox: Story = {
  parameters: previewScenario('pit-limiter'),
  args: { leavingBox: true, distToBoxM: 60 },
};

// Off pit road with the limiter released: the lane stops applying, the speed
// column says GO and the lane column becomes the arrows that go with it.
export const PitExitGo: Story = {
  parameters: previewScenario('pit-lane'),
  args: { onPitRoad: false },
};
