import { describe, expect, it } from 'vitest';
import { mockCarDynamics } from '@features/preview/mocks/dynamics';
import { trackHeadingAt } from './rejoin-heading';
import {
  formatRejoinCountdown,
  RejoinState,
  type RejoinSample,
} from './rejoin-state';
import { estimateRejoinTraffic } from './rejoin-traffic';
import type {
  CarIdxFrame,
  RelativeFrame,
} from '@shared/contracts/generated/bindings';

const standing = mockCarDynamics({
  speed: 0,
  yaw: 0,
  yaw_rate: 0,
  velocity_x: 0,
  velocity_y: 0,
});
const rolling = { ...standing, velocity_x: 12, speed: 12 };
const offTrack = {
  surface: 'OffTrack',
  fraction: 0.5,
  dynamics: standing,
} as const;
const quietTraffic = {
  arrivalS: null,
  nearby: false,
  uncertain: false,
  groupSize: 0,
  waitForGapS: 0,
  windowRemainingS: null,
};
const nearbyTraffic = { ...quietTraffic, nearby: true };

const observe = (
  state: RejoinState,
  times: number[],
  sample: Omit<RejoinSample, 'nowS'>
) => {
  for (const nowS of times) {
    state.observe({ ...sample, nowS });
  }
};

describe('rejoin incident state', () => {
  it('shows the widget on the first off-track sample', () => {
    const state = new RejoinState();
    observe(state, [0], { ...offTrack, surface: 'OnTrack' });
    expect(state.status).toBeNull();

    observe(state, [0.1], offTrack);
    expect(state.status).toBe('hold');
  });

  it.each([Math.PI / 2, Math.PI])(
    'latches a slow car facing %.2f radians from its course even if it stopped rotating',
    (yaw) => {
      const state = new RejoinState();
      const onTrack = { ...offTrack, surface: 'OnTrack' } as const;
      observe(state, [0], { ...onTrack, dynamics: rolling });
      observe(state, [0.1], { ...onTrack, fraction: 0.501, dynamics: rolling });
      observe(state, [0.2, 0.4, 0.6], {
        ...onTrack,
        fraction: 0.501,
        dynamics: { ...standing, yaw, speed: 4, velocity_x: 4 },
      });
      expect(state.status).toBe('hold');
    }
  );

  it('uses total speed for the slow spin check', () => {
    const state = new RejoinState();
    const onTrack = { ...offTrack, surface: 'OnTrack' } as const;
    observe(state, [0], { ...onTrack, dynamics: rolling });
    observe(state, [0.1], { ...onTrack, fraction: 0.501, dynamics: rolling });
    observe(state, [0.2, 0.4, 0.6], {
      ...onTrack,
      fraction: 0.501,
      dynamics: { ...standing, yaw: Math.PI, speed: 20, velocity_y: 20 },
    });
    expect(state.status).toBeNull();
  });

  it.each([
    { speed: 0.000204, yawDeg: 54.84615, expected: 'hold' },
    { speed: 4, yawDeg: 54.84615, expected: null },
    { speed: 0, yawDeg: 34, expected: null },
  ] as const)(
    'evaluates a nose angle of $yawDeg degrees at $speed m/s',
    ({ speed, yawDeg, expected }) => {
      const state = new RejoinState();
      observe(state, [0, 0.2, 0.4], {
        surface: 'OnTrack',
        fraction: 0.7053791,
        trackHeadingRad: (13.57602 * Math.PI) / 180,
        dynamics: { ...standing, speed, yaw: (yawDeg * Math.PI) / 180 },
      });
      expect(state.status).toBe(expected);
    }
  );

  it('uses the recorded track direction without a driving history', () => {
    const points = [
      { x: 4, y: 0, pct: 0.001 },
      { x: -4, y: 0, pct: 0.999 },
    ];
    const trackHeadingRad = trackHeadingAt(points, 0, 4000);
    expect(trackHeadingRad).toBeCloseTo(Math.PI / 2);
    expect(trackHeadingAt(points, 0.5, 4000)).toBeNull();

    const sample = {
      ...offTrack,
      surface: 'OnTrack',
      fraction: 0,
      trackHeadingRad,
    } as const;
    const crosswise = new RejoinState();
    observe(crosswise, [0, 0.2, 0.4], sample);
    expect(crosswise.status).toBe('hold');

    const aligned = new RejoinState();
    observe(aligned, [0, 0.2, 0.4], {
      ...sample,
      dynamics: { ...standing, yaw: Math.PI / 2 },
    });
    expect(aligned.status).toBeNull();
  });
  it('latches an on-track spin that slows before the yaw-rate threshold', () => {
    const state = new RejoinState();
    const onTrack = { ...offTrack, surface: 'OnTrack' } as const;
    observe(state, [0], { ...onTrack, dynamics: rolling });
    observe(state, [0.1], { ...onTrack, fraction: 0.501, dynamics: rolling });
    observe(state, [0.2, 0.4, 0.6], {
      ...onTrack,
      fraction: 0.501,
      dynamics: { ...standing, yaw: 2.2, yaw_rate: 0.9, velocity_y: 3 },
    });
    expect(state.status).toBe('hold');
  });

  it('stays hidden through a hairpin followed by a stop', () => {
    const state = new RejoinState();
    const onTrack = { ...offTrack, surface: 'OnTrack' } as const;

    for (let sample = 0; sample <= 18; sample += 1) {
      observe(state, [sample / 10], {
        ...onTrack,
        dynamics: { ...rolling, yaw: sample * 0.13, yaw_rate: 1.3 },
        fraction: 0.5 + sample / 1000,
      });
    }

    observe(state, [2, 2.4, 2.8], {
      ...onTrack,
      dynamics: { ...standing, yaw: 2.34 },
      fraction: 0.518,
    });
    expect(state.status).toBeNull();
  });

  it('keeps the learned heading current through a slow turn', () => {
    const state = new RejoinState();
    const onTrack = { ...offTrack, surface: 'OnTrack' } as const;
    observe(state, [0], { ...onTrack, dynamics: rolling });
    observe(state, [0.1], { ...onTrack, fraction: 0.501, dynamics: rolling });

    for (let sample = 0; sample <= 16; sample += 1) {
      observe(state, [0.2 + sample / 10], {
        ...onTrack,
        fraction: 0.502 + sample / 10000,
        dynamics: {
          ...standing,
          yaw: sample * 0.12,
          yaw_rate: 1.2,
          speed: 4,
          velocity_x: 4,
        },
      });
    }

    observe(state, [2, 2.2, 2.4], {
      ...onTrack,
      fraction: 0.5036,
      dynamics: { ...standing, yaw: 1.92 },
    });
    expect(state.status).toBeNull();
  });

  it.each(['yaw_rate', 'velocity_y'] as const)(
    'requires a fresh second of recovery after missing %s',
    (field) => {
      const state = new RejoinState();
      observe(state, [0], offTrack);
      state.checkTraffic(2, quietTraffic);
      const drive = (nowS: number, dynamics: typeof rolling) =>
        state.observe({
          nowS,
          surface: 'OnTrack',
          fraction: 0.5 + nowS / 100,
          dynamics,
        });

      for (const nowS of [0.2, 0.4, 0.6, 0.8]) {
        drive(nowS, rolling);
      }

      drive(1, { ...rolling, [field]: null });
      state.checkTraffic(2, quietTraffic);
      expect(state.status).toBe('hold');
      for (const nowS of [1.2, 1.4, 1.6, 1.8, 2]) {
        drive(nowS, rolling);
      }

      expect(state.status).toBe('hold');
      drive(2.2, rolling);
      expect(state.status).toBeNull();
    }
  );

  it('detects a spin on the racing surface and waits for sustained forward progress', () => {
    const state = new RejoinState();
    const onTrack = { ...offTrack, surface: 'OnTrack' } as const;
    observe(state, [0], { ...onTrack, dynamics: rolling });
    observe(state, [0.1], { ...onTrack, fraction: 0.501, dynamics: rolling });
    observe(state, [0.2, 0.4, 0.6], {
      ...onTrack,
      dynamics: { ...standing, yaw: 2.5, yaw_rate: 2, velocity_y: 9 },
    });
    expect(state.status).toBe('hold');

    observe(state, [0.7, 1, 1.3], { ...onTrack, dynamics: standing });
    expect(state.status).toBe('hold');

    for (let index = 1; index <= 12; index += 1) {
      observe(state, [1.4 + index / 10], {
        ...onTrack,
        dynamics: rolling,
        fraction: 0.5 + index / 1000,
      });
    }

    expect(state.status).toBeNull();
  });

  it('clears on the first sample beyond the selected gap', () => {
    const state = new RejoinState();
    observe(state, [0], offTrack);
    const minimumGapS = 2;
    state.checkTraffic(minimumGapS, nearbyTraffic);
    expect(state.status).toBe('hold');

    state.checkTraffic(minimumGapS, { ...quietTraffic, arrivalS: 2.01 });
    expect(state.status).toBe('clear');
    state.checkTraffic(minimumGapS, { ...quietTraffic, arrivalS: 2 });
    expect(state.status).toBe('hold');
    state.checkTraffic(minimumGapS, quietTraffic);
    expect(state.status).toBe('clear');
  });

  it.each([nearbyTraffic, { ...quietTraffic, uncertain: true }])(
    'holds after clearance when traffic disallows re-entry',
    (traffic) => {
      const state = new RejoinState();
      observe(state, [0], offTrack);
      state.checkTraffic(2, quietTraffic);
      expect(state.status).toBe('clear');

      state.checkTraffic(2, traffic);
      expect(state.status).toBe('hold');
    }
  );

  it('counts down to clearance on HOLD and until the window closes on CLEAR', () => {
    const state = new RejoinState();
    observe(state, [0], offTrack);
    const blocked = { ...quietTraffic, arrivalS: 1, waitForGapS: 7.4 };
    state.checkTraffic(2, blocked);
    expect(state.countdownS(blocked)).toBe(7.4);

    const opening = { ...quietTraffic, arrivalS: 8, windowRemainingS: 6 };
    state.checkTraffic(2, opening);
    expect(state.countdownS(opening)).toBe(6);
    expect(state.countdownS(quietTraffic)).toBeNull();
  });

  it('rounds the hold estimate up and the clear window down', () => {
    expect(formatRejoinCountdown(3.24, 'hold')).toBe('3.3\u00a0s');
    expect(formatRejoinCountdown(3.24, 'clear')).toBe('3.2\u00a0s');
    expect(formatRejoinCountdown(null, 'hold')).toBe('');
  });
});

describe('traffic arrival at the rejoin location', () => {
  const trackLengthM = 3000;
  const cars = {
    car_idx_lap_dist_pct: [0.02, 0.97, 0.01, 0.04],
    car_idx_track_surface: ['OffTrack', 'OnTrack', 'OnTrack', 'OnTrack'],
    car_idx_on_pit_road: [false, false, true, false],
    spotter: 'clear',
  } as CarIdxFrame;
  const relative = {
    playerCarIdx: 0,
    entries: [
      { carIdx: 1, speed: 30 },
      { carIdx: 2, speed: 20 },
      { carIdx: 3, speed: 30 },
    ],
  } as RelativeFrame;

  it('uses the next arrival across start/finish and skips pit-lane traffic', () => {
    const traffic = estimateRejoinTraffic(
      cars,
      relative,
      0,
      0.02,
      trackLengthM,
      10
    );
    expect(traffic.arrivalS).toBeCloseTo(5);
    expect(traffic.nearby).toBe(false);
    expect(traffic.uncertain).toBe(false);
  });

  it('counts a longer forward arc on a short track and skips the car that just passed', () => {
    const traffic = estimateRejoinTraffic(
      { ...cars, car_idx_lap_dist_pct: [0.1, 0.45, -1, 0.12] },
      {
        ...relative,
        entries: [
          { ...relative.entries[0], speed: 35 },
          { ...relative.entries[2], speed: 100 },
        ],
      },
      0,
      0.1,
      100,
      2
    );
    expect(traffic.arrivalS).toBeCloseTo(65 / 35);
    expect(traffic.groupSize).toBe(1);
  });

  it('keeps an approaching car with missing speed uncertain', () => {
    const missingSpeed = { ...relative, entries: relative.entries.slice(1) };
    const traffic = estimateRejoinTraffic(
      cars,
      missingSpeed,
      0,
      0.02,
      trackLengthM,
      10
    );
    expect(traffic.uncertain).toBe(true);
    expect(traffic.groupSize).toBe(0);
    expect(traffic.waitForGapS).toBeNull();
  });

  it('counts the approaching pack up to the next usable gap', () => {
    const speedMps = 30;
    const playerFraction = 0.5;
    const arrivalsS = [1, 2.5, 4, 5.5, 7.7, 8.3];
    const pack = {
      ...cars,
      car_idx_lap_dist_pct: [
        playerFraction,
        ...arrivalsS.map(
          (arrivalS) => playerFraction - (arrivalS * speedMps) / trackLengthM
        ),
      ],
      car_idx_track_surface: [
        'OffTrack',
        ...arrivalsS.map(() => 'OnTrack' as const),
      ],
      car_idx_on_pit_road: [false, ...arrivalsS.map(() => false)],
    } satisfies CarIdxFrame;
    const packRelative = {
      ...relative,
      entries: arrivalsS.map((_, index) => ({
        ...relative.entries[0],
        carIdx: index + 1,
        speed: speedMps,
      })),
    };

    const traffic = estimateRejoinTraffic(
      pack,
      packRelative,
      0,
      playerFraction,
      trackLengthM,
      2
    );
    expect(traffic.arrivalS).toBeCloseTo(1);
    expect(traffic.groupSize).toBe(4);
    expect(traffic.waitForGapS).toBeCloseTo(5.5);
  });

  it('clears once the car has passed and the next is outside the selected gap', () => {
    const traffic = estimateRejoinTraffic(
      { ...cars, car_idx_lap_dist_pct: [0.02, 0.97, 0.01, 0.025] },
      relative,
      0,
      0.02,
      trackLengthM,
      2
    );
    const state = new RejoinState();
    observe(state, [0], offTrack);
    state.checkTraffic(2, traffic);
    expect(state.status).toBe('clear');
    expect(traffic.nearby).toBe(false);
    expect(traffic.waitForGapS).toBe(0);
    expect(traffic.windowRemainingS).toBeCloseTo(3);
  });

  it('keeps HOLD while the spotter still reports a car alongside', () => {
    const traffic = estimateRejoinTraffic(
      {
        ...cars,
        car_idx_lap_dist_pct: [0.02, 0.97, 0.01, 0.025],
        spotter: 'carLeft',
      },
      relative,
      0,
      0.02,
      trackLengthM,
      2
    );
    expect(traffic.nearby).toBe(true);
    expect(traffic.waitForGapS).toBeNull();
    expect(traffic.groupSize).toBe(0);
  });

  it('clears the estimate if the spotter can refer to a stopped car just ahead', () => {
    const field = { ...cars, car_idx_lap_dist_pct: [0.02, 0.015, 0.01, 0.025] };
    const stoppedAhead = {
      ...relative,
      entries: [relative.entries[0], { ...relative.entries[2], speed: 0 }],
    };
    const alongside = estimateRejoinTraffic(
      { ...field, spotter: 'carLeft' },
      stoppedAhead,
      0,
      0.02,
      trackLengthM,
      2
    );
    expect(alongside.waitForGapS).toBeNull();
    expect(alongside.groupSize).toBe(0);

    const unblocked = estimateRejoinTraffic(
      field,
      stoppedAhead,
      0,
      0.02,
      trackLengthM,
      2
    );
    expect(unblocked.waitForGapS).toBeCloseTo(0.5);
    expect(unblocked.groupSize).toBe(1);
  });

  it('requires tracked traffic for every spotter blocker', () => {
    const field = {
      ...cars,
      car_idx_lap_dist_pct: [0.02, 0.015, 0.01, -1],
      car_idx_track_surface: ['OffTrack', 'OnTrack', 'OnTrack', 'NotInWorld'],
    } satisfies CarIdxFrame;
    const unmatched = estimateRejoinTraffic(
      { ...field, spotter: 'carLeftRight' },
      relative,
      0,
      0.02,
      trackLengthM,
      2
    );
    expect(unmatched.waitForGapS).toBeNull();
    expect(unmatched.groupSize).toBe(0);

    const matched = estimateRejoinTraffic(
      { ...field, spotter: 'carLeft' },
      relative,
      0,
      0.02,
      trackLengthM,
      2
    );
    expect(matched.waitForGapS).toBeCloseTo(0.5);
    expect(matched.groupSize).toBe(1);
  });
});
