import type { TrackPoint } from '@shared/contracts/generated/bindings';
import { validLapFraction } from './rejoin-traffic';

const MAX_SEGMENT_LENGTH_M = 40;

export const trackHeadingAt = (
  points: readonly TrackPoint[],
  fraction: number | undefined,
  trackLengthM: number
): number | null => {
  if (
    points.length < 2 ||
    !validLapFraction(fraction) ||
    !Number.isFinite(trackLengthM) ||
    trackLengthM <= 0
  ) {
    return null;
  }

  const position = fraction % 1;
  let lower = 0;
  let upper = points.length;

  while (lower < upper) {
    const middle = Math.floor((lower + upper) / 2);

    if (points[middle].pct <= position) {
      lower = middle + 1;
    } else {
      upper = middle;
    }
  }

  const before = points[lower - 1] ?? points[points.length - 1];
  const after = points[lower] ?? points[0];
  const segmentLengthM = ((after.pct - before.pct + 1) % 1) * trackLengthM;
  const deltaX = after.x - before.x;
  const deltaY = after.y - before.y;
  const chordLengthM = Math.hypot(deltaX, deltaY);

  if (
    !Number.isFinite(segmentLengthM) ||
    segmentLengthM <= 0 ||
    segmentLengthM > MAX_SEGMENT_LENGTH_M ||
    !Number.isFinite(chordLengthM) ||
    chordLengthM <= 0
  ) {
    return null;
  }

  // The recorder integrates x from sin(yaw) and y from cos(yaw).
  return Math.atan2(deltaX, deltaY);
};
