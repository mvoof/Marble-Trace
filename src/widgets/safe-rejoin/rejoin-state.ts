import type {
  CarDynamicsFrame,
  TrackSurface,
} from '@shared/contracts/generated/bindings';
import {
  validLapFraction,
  wrappedLapDelta,
  type RejoinTraffic,
} from './rejoin-traffic';

const SPIN_CONFIRM_S = 0.3;
const RECOVERY_CONFIRM_S = 1;
const MAX_SAMPLE_GAP_S = 0.5;
const PROGRESS_FRESH_S = 0.25;
const TRACKING_SPEED_MPS = 0.5;
const ROLLING_MPS = 5;
const RECOVERED_MPS = 8;
const SPIN_RATE_RAD_S = 1.4;
const ALIGNED_ANGLE_RAD = Math.PI / 3;
const SIDEWAYS_ANGLE_RAD = (5 * Math.PI) / 12;
const NEAR_STOP_MAX_SPEED_MPS = 1.4;
const NEAR_STOP_ANGLE_RAD = (35 * Math.PI) / 180;
const SLIP_RATIO = 0.6;
const MAX_DISPLAY_SECONDS = 99;

export type RejoinStatus = 'hold' | 'clear';
export const SLOW_SPIN_MAX_SPEED_MPS = 8;

export interface RejoinSample {
  nowS: number;
  surface: TrackSurface | undefined;
  fraction: number | undefined;
  dynamics: CarDynamicsFrame | null;
  trackHeadingRad?: number | null;
}

const angleBetween = (first: number, second: number) => {
  const difference = first - second;

  return Math.abs(Math.atan2(Math.sin(difference), Math.cos(difference)));
};

export class RejoinState {
  status: RejoinStatus | null = null;

  private lastSampleS: number | null = null;
  private previousFraction: number | undefined;
  private lastForwardProgressS: number | null = null;
  private heading: number | null = null;
  private spinSince: number | null = null;
  private recoveredSince: number | null = null;
  private rotating = false;
  private sliding = false;
  private hasMotionData = false;

  observe({
    nowS,
    surface,
    fraction,
    dynamics,
    trackHeadingRad,
  }: RejoinSample) {
    if (
      this.lastSampleS !== null &&
      nowS - this.lastSampleS > MAX_SAMPLE_GAP_S
    ) {
      this.spinSince = null;
      this.recoveredSince = null;
      this.previousFraction = undefined;
      this.lastForwardProgressS = null;
      this.heading = null;

      if (this.status !== null) {
        this.status = 'hold';
      }
    }

    this.lastSampleS = nowS;
    const previousFraction = this.previousFraction;
    this.previousFraction = fraction;
    let advanced = false;
    if (!validLapFraction(fraction)) {
      this.lastForwardProgressS = null;
    } else if (
      validLapFraction(previousFraction) &&
      previousFraction !== fraction
    ) {
      advanced = wrappedLapDelta(previousFraction, fraction) > 0;
      this.lastForwardProgressS = advanced ? nowS : null;
    }

    const forwardProgress =
      this.lastForwardProgressS !== null &&
      nowS - this.lastForwardProgressS <= PROGRESS_FRESH_S;
    const yaw = dynamics?.yaw ?? null;
    const forwardSpeed = dynamics?.velocity_x ?? null;
    const lateralVelocity = dynamics?.velocity_y ?? null;
    const yawRate = dynamics?.yaw_rate ?? null;
    this.hasMotionData =
      Number.isFinite(forwardSpeed) &&
      Number.isFinite(lateralVelocity) &&
      Number.isFinite(yawRate);
    this.rotating = yawRate !== null && Math.abs(yawRate) >= SPIN_RATE_RAD_S;
    this.sliding =
      lateralVelocity !== null &&
      forwardSpeed !== null &&
      Math.abs(lateralVelocity) >
        Math.max(ROLLING_MPS, Math.abs(forwardSpeed) * SLIP_RATIO);
    const canTrackCourse =
      advanced &&
      this.hasMotionData &&
      forwardSpeed !== null &&
      forwardSpeed >= TRACKING_SPEED_MPS &&
      !this.rotating &&
      !this.sliding;

    const offTrack = surface === 'OffTrack';
    const headingChange =
      yaw !== null && this.heading !== null
        ? angleBetween(yaw, this.heading)
        : 0;
    const displacedHeading = headingChange >= ALIGNED_ANGLE_RAD;
    const courseHeading =
      trackHeadingRad ?? (canTrackCourse ? null : this.heading);
    const misalignmentThreshold =
      dynamics !== null && dynamics.speed <= NEAR_STOP_MAX_SPEED_MPS
        ? NEAR_STOP_ANGLE_RAD
        : SIDEWAYS_ANGLE_RAD;
    const slowAndMisaligned =
      dynamics !== null &&
      dynamics.speed <= SLOW_SPIN_MAX_SPEED_MPS &&
      yaw !== null &&
      courseHeading !== null &&
      angleBetween(yaw, courseHeading) >= misalignmentThreshold;
    const spinningInPlace = dynamics !== null && dynamics.speed < ROLLING_MPS;
    const spun =
      surface === 'OnTrack' &&
      (slowAndMisaligned ||
        (this.rotating &&
          (this.sliding || displacedHeading || spinningInPlace)) ||
        (this.spinSince !== null &&
          displacedHeading &&
          forwardSpeed !== null &&
          forwardSpeed < RECOVERED_MPS));
    this.spinSince = spun ? (this.spinSince ?? nowS) : null;

    if (this.status === null) {
      if (
        offTrack ||
        (this.spinSince !== null && nowS - this.spinSince >= SPIN_CONFIRM_S)
      ) {
        this.status = 'hold';
      } else if (
        yaw !== null &&
        surface === 'OnTrack' &&
        canTrackCourse &&
        !spun
      ) {
        this.heading = yaw;
      }

      return;
    }

    if (!this.hasMotionData) {
      this.status = 'hold';
      this.recoveredSince = null;

      return;
    }

    // Sustained forward lap progress also works in a corner where the heading
    // at the point of re-entry differs from the one we saw before the spin.
    const recovered =
      surface === 'OnTrack' &&
      forwardProgress &&
      forwardSpeed !== null &&
      forwardSpeed >= RECOVERED_MPS &&
      !this.rotating &&
      !this.sliding;
    this.recoveredSince = recovered ? (this.recoveredSince ?? nowS) : null;

    if (
      this.recoveredSince !== null &&
      nowS - this.recoveredSince >= RECOVERY_CONFIRM_S
    ) {
      this.status = null;
      this.heading = yaw;
      this.spinSince = null;
      this.recoveredSince = null;
    }
  }

  checkTraffic(minimumGapS: number, traffic: RejoinTraffic) {
    const { arrivalS, nearby, uncertain } = traffic;
    const danger =
      this.rotating ||
      this.sliding ||
      !this.hasMotionData ||
      nearby ||
      uncertain;

    if (danger || (arrivalS !== null && arrivalS <= minimumGapS)) {
      this.status = 'hold';

      return;
    }

    this.status = 'clear';
  }

  countdownS(traffic: RejoinTraffic) {
    if (this.status === 'clear') {
      return traffic.windowRemainingS;
    }

    if (
      this.status !== 'hold' ||
      !this.hasMotionData ||
      this.rotating ||
      this.sliding
    ) {
      return null;
    }

    return traffic.waitForGapS;
  }
}

export const formatRejoinCountdown = (
  seconds: number | null,
  status: RejoinStatus | null
) => {
  if (seconds === null || status === null || seconds <= 0) {
    return '';
  }

  if (seconds > MAX_DISPLAY_SECONDS) {
    return `${MAX_DISPLAY_SECONDS}+\u00a0s`;
  }

  const precision = seconds < 10 ? 10 : 1;
  const round = status === 'hold' ? Math.ceil : Math.floor;
  const display = round(seconds * precision) / precision;

  return `${display.toFixed(display < 10 ? 1 : 0)}\u00a0s`;
};
