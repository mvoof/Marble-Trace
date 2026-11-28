import { action, makeObservable, observable, reaction } from 'mobx';
import type { BackendComputedStore } from '@entities/cars/computed.store';
import type { CarsStore } from '@entities/cars/cars.store';
import type { LiveWidgetsView } from '@entities/layout/live-widgets.store';
import type { PlayerStore } from '@entities/player/player.store';
import type { SessionStore } from '@entities/session/session.store';
import type { TrackMapWidgetStore } from '@entities/track/track-map.store';
import { useWidgetInstanceStore } from '@entities/widget/widget-instance-context';
import type { WidgetInstanceContext } from '@entities/widget/widget-instances.store';
import type { SelfHidingWidgetStore } from '@features/widget-auto-hide/widget-auto-hide.store';
import { estimateRejoinTraffic } from './rejoin-traffic';
import { trackHeadingAt } from './rejoin-heading';
import {
  formatRejoinCountdown,
  RejoinState,
  SLOW_SPIN_MAX_SPEED_MPS,
  type RejoinStatus,
} from './rejoin-state';
import type { SafeRejoinWidgetSettings } from './settings-schema';

interface SafeRejoinDeps {
  cars: CarsStore;
  backendComputed: BackendComputedStore;
  player: PlayerStore;
  session: SessionStore;
  liveWidgets: LiveWidgetsView;
  trackMapWidget: TrackMapWidgetStore;
  readonly startsWidgetStores: boolean;
}

export class SafeRejoinWidgetStore implements SelfHidingWidgetStore {
  status: RejoinStatus | null = null;
  timerText = '';
  groupText = '';

  private state = new RejoinState();
  private sessionKey: string | null = null;
  private readonly stop: () => void;

  constructor({ core, instanceId }: WidgetInstanceContext<SafeRejoinDeps>) {
    makeObservable(this, {
      status: observable,
      timerText: observable,
      groupText: observable,
    });

    this.stop = reaction(
      () => {
        const { minimumGapS } =
          core.liveWidgets.getSettings<SafeRejoinWidgetSettings>(instanceId);
        const session = core.session.sessionInfo;

        return {
          dynamics: core.player.carDynamics,
          cars: core.cars.carIdx,
          relative: core.backendComputed.relative,
          isDriving: core.player.isOnTrack && !core.player.isTowing,
          sessionState: core.session.session?.session_state,
          trackLengthM: session?.trackLengthM ?? 0,
          trackId: session?.trackId,
          trackShape: core.trackMapWidget.trackShape,
          playerIdx: session?.playerCarIdx ?? -1,
          sessionKey: session
            ? `${session.trackId}/${session.trackConfigName}/${session.currentSessionNum}/${session.playerCarIdx}`
            : null,
          minimumGapS,
        };
      },
      action(
        ({
          dynamics,
          cars,
          relative,
          isDriving,
          sessionState,
          trackLengthM,
          trackId,
          trackShape,
          playerIdx,
          sessionKey,
          minimumGapS,
        }) => {
          if (sessionKey !== this.sessionKey) {
            this.reset();
            this.sessionKey = sessionKey;
          }

          const surface = cars?.car_idx_track_surface[playerIdx];

          if (
            !cars ||
            !isDriving ||
            (sessionState !== 'Racing' && sessionState !== 'Checkered') ||
            (surface !== 'OffTrack' && surface !== 'OnTrack') ||
            cars.car_idx_on_pit_road[playerIdx]
          ) {
            this.reset();

            return;
          }

          const fraction = cars.car_idx_lap_dist_pct[playerIdx];
          const nowS = performance.now() / 1000;

          if (!core.startsWidgetStores) {
            this.state = new RejoinState();
          }

          const trackHeadingRad =
            surface === 'OnTrack' &&
            dynamics &&
            dynamics.speed <= SLOW_SPIN_MAX_SPEED_MPS &&
            trackShape &&
            trackShape.trackId === trackId
              ? trackHeadingAt(trackShape.points, fraction, trackLengthM)
              : null;
          this.state.observe({
            nowS,
            surface,
            fraction,
            dynamics,
            trackHeadingRad,
          });

          if (this.state.status === null) {
            this.status = null;
            this.timerText = '';
            this.groupText = '';

            return;
          }

          const traffic = estimateRejoinTraffic(
            cars,
            relative,
            playerIdx,
            fraction,
            trackLengthM,
            minimumGapS
          );
          const hasMotionData =
            dynamics?.yaw_rate != null &&
            dynamics.velocity_x !== null &&
            dynamics.velocity_y !== null;
          this.state.checkTraffic(minimumGapS, traffic, hasMotionData);
          this.timerText = formatRejoinCountdown(
            this.state.countdownS(traffic, hasMotionData),
            this.state.status
          );
          this.groupText =
            this.state.status === 'hold' &&
            this.timerText &&
            traffic.groupSize > 1
              ? `×${traffic.groupSize}`
              : '';
          this.status = this.state.status;
        }
      ),
      { fireImmediately: true }
    );
  }

  get isVisible() {
    return this.status !== null;
  }

  dispose() {
    this.stop();
  }

  private reset() {
    this.state = new RejoinState();
    this.status = null;
    this.timerText = '';
    this.groupText = '';
  }
}

export const useSafeRejoinStore = () =>
  useWidgetInstanceStore<SafeRejoinWidgetStore>();
