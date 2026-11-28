import type { PreviewTarget } from './preview-target';
import { seedSampleTelemetry } from './sample-telemetry';

const PLAYER_FRACTION = 0.5;
const OPPONENT_SPEED_MPS = 40;

export const seedSafeRejoin = (
  store: PreviewTarget,
  arrivalsS: readonly number[]
) => {
  seedSampleTelemetry(store);
  const { carIdx: cars } = store.cars;
  const { relative } = store.backendComputed;
  const { session, sessionInfo } = store.session;
  const { carDynamics, carStatus } = store.player;
  const player = relative?.entries.find((entry) => entry.isPlayer);

  if (
    !cars ||
    !session ||
    !sessionInfo ||
    !carDynamics ||
    !carStatus ||
    !relative ||
    !player
  ) {
    return;
  }

  const opponents = relative.entries
    .filter((entry) => !entry.isPlayer)
    .slice(0, arrivalsS.length)
    .map((entry, index) => ({
      ...entry,
      lapDistPct:
        PLAYER_FRACTION -
        (OPPONENT_SPEED_MPS * arrivalsS[index]) / sessionInfo.trackLengthM,
      speed: OPPONENT_SPEED_MPS,
      trackSurface: 'OnTrack' as const,
      onPitRoad: false,
    }));
  const opponentsByIdx = new Map(
    opponents.map((entry) => [entry.carIdx, entry])
  );

  store.cars.updateCarIdx({
    ...cars,
    spotter: 'clear',
    car_idx_lap_dist_pct: cars.car_idx_lap_dist_pct.map((_, index) => {
      if (index === player.carIdx) {
        return PLAYER_FRACTION;
      }

      return opponentsByIdx.get(index)?.lapDistPct ?? -1;
    }),
    car_idx_track_surface: cars.car_idx_track_surface.map((_, index) => {
      if (index === player.carIdx) {
        return 'OffTrack';
      }

      return opponentsByIdx.has(index) ? 'OnTrack' : 'NotInWorld';
    }),
    car_idx_on_pit_road: cars.car_idx_on_pit_road.map(() => false),
  });
  store.backendComputed.updateRelative({
    playerCarIdx: player.carIdx,
    entries: [
      {
        ...player,
        lapDistPct: PLAYER_FRACTION,
        speed: 0,
        trackSurface: 'OffTrack',
      },
      ...opponents,
    ],
  });
  store.player.updateCarDynamics({
    ...carDynamics,
    speed: 0,
    velocity_x: 0,
    velocity_y: 0,
    yaw: 0,
    yaw_rate: 0,
  });
  store.player.updateCarStatus({
    ...carStatus,
    is_on_track: true,
    on_pit_road: false,
  });
  store.session.updateSession({ ...session, session_state: 'Racing' });
};
