import type {
  CarIdxFrame,
  RelativeFrame,
} from '@shared/contracts/generated/bindings';

const NEARBY_DISTANCE_M = 25;
const MAX_APPROACH_SPEED_MPS = 150;

export type RejoinTraffic = {
  arrivalS: number | null;
  groupSize: number;
  nearby: boolean;
  uncertain: boolean;
  waitForGapS: number | null;
  windowRemainingS: number | null;
};

const UNKNOWN_TRAFFIC: RejoinTraffic = {
  arrivalS: null,
  groupSize: 0,
  nearby: false,
  uncertain: true,
  waitForGapS: null,
  windowRemainingS: null,
};

export const validLapFraction = (
  fraction: number | undefined
): fraction is number =>
  fraction !== undefined && fraction >= 0 && fraction <= 1;

export const wrappedLapDelta = (from: number, to: number) => {
  const forwardDelta = (to - from + 1) % 1;

  return forwardDelta > 0.5 ? forwardDelta - 1 : forwardDelta;
};

export const estimateRejoinTraffic = (
  cars: CarIdxFrame,
  relative: RelativeFrame | null,
  playerIdx: number,
  playerFraction: number | undefined,
  trackLengthM: number,
  minimumGapS: number
): RejoinTraffic => {
  if (
    !validLapFraction(playerFraction) ||
    !Number.isFinite(trackLengthM) ||
    trackLengthM <= 0
  ) {
    return UNKNOWN_TRAFFIC;
  }

  const arrivals: {
    arrivalS: number;
    startsBlockingS: number;
  }[] = [];
  const spotterNearby =
    cars.spotter !== null && cars.spotter !== 'off' && cars.spotter !== 'clear';
  let nearby = spotterNearby;
  let trackedNearby = false;
  let unknownDeparture = false;
  let uncertain = relative?.playerCarIdx !== playerIdx;
  let unknownArrivalLowerBoundS: number | null = null;
  let arrivalS: number | null = null;
  let windowRemainingS: number | null = null;
  const speeds = new Map(
    relative?.entries.map((entry) => [entry.carIdx, entry.speed])
  );

  for (const [carIdx, surface] of cars.car_idx_track_surface.entries()) {
    if (
      carIdx === playerIdx ||
      surface === 'NotInWorld' ||
      surface === 'InPitStall' ||
      cars.car_idx_on_pit_road[carIdx]
    ) {
      continue;
    }

    const fraction = cars.car_idx_lap_dist_pct[carIdx];

    if (!validLapFraction(fraction)) {
      uncertain = true;
      continue;
    }

    const distanceM = wrappedLapDelta(fraction, playerFraction) * trackLengthM;

    if (distanceM < 0) {
      continue;
    }

    const carNearby = distanceM <= NEARBY_DISTANCE_M;
    nearby ||= carNearby;

    const speed = speeds.get(carIdx);

    if (speed == null || !Number.isFinite(speed)) {
      const soonestArrivalS = distanceM / MAX_APPROACH_SPEED_MPS;
      uncertain ||= soonestArrivalS <= minimumGapS;
      unknownArrivalLowerBoundS = Math.min(
        unknownArrivalLowerBoundS ?? soonestArrivalS,
        soonestArrivalS
      );
      unknownDeparture ||= carNearby;
      continue;
    }

    if (speed <= 0) {
      unknownDeparture ||= carNearby;
      continue;
    }

    trackedNearby ||= carNearby;
    const carArrivalS = distanceM / speed;
    const zoneEntryS = (distanceM - NEARBY_DISTANCE_M) / speed;
    const holdBeginsS = Math.min(carArrivalS - minimumGapS, zoneEntryS);
    arrivals.push({
      arrivalS: carArrivalS,
      startsBlockingS: holdBeginsS,
    });

    arrivalS = Math.min(arrivalS ?? carArrivalS, carArrivalS);
    windowRemainingS = Math.min(windowRemainingS ?? holdBeginsS, holdBeginsS);
  }

  // The first gap between blocking cars ends the wait.
  arrivals.sort(
    (first, second) => first.startsBlockingS - second.startsBlockingS
  );
  let occupiedUntilS = 0;
  let groupSize = 0;

  for (const car of arrivals) {
    if (car.startsBlockingS > occupiedUntilS) {
      break;
    }

    occupiedUntilS = Math.max(occupiedUntilS, car.arrivalS);

    groupSize += 1;
  }

  const unknownCouldExtendWait =
    unknownArrivalLowerBoundS !== null &&
    unknownArrivalLowerBoundS <= occupiedUntilS + minimumGapS;
  const canPredictGap =
    !uncertain &&
    !unknownDeparture &&
    !unknownCouldExtendWait &&
    (!spotterNearby || trackedNearby);
  const unknownCouldCloseWindow =
    unknownArrivalLowerBoundS !== null &&
    windowRemainingS !== null &&
    unknownArrivalLowerBoundS - minimumGapS < windowRemainingS;

  return {
    arrivalS,
    nearby,
    uncertain,
    groupSize: canPredictGap ? groupSize : 0,
    waitForGapS: canPredictGap ? occupiedUntilS : null,
    windowRemainingS:
      uncertain || unknownCouldCloseWindow ? null : windowRemainingS,
  };
};
