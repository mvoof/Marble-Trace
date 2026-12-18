import { TrackSurface } from '@shared/contracts/domain';
import { describe, expect, it } from 'vitest';

import type { FlagType } from '@shared/contracts/domain';
import { formatDelta, getGameDelta } from '@shared/lib/delta-utils';
import {
  getIncidentPenaltyStatus,
  isNearIncidentLimit,
  isNearIncidentPenalty,
} from '@shared/lib/driver';
import { resolveSessionLaps } from '@shared/lib/telemetry-format';
import {
  isLapLimitedSession,
  isSessionEnded,
  resolveSessionClock,
} from '@shared/lib/timer-utils';
import { RendererCore } from '@app/roots/renderer-core';
import { WIDGETS } from '@entities/widget/widget-catalog';
import { PACE_CAR_IDX } from './mocks/field';
import { PREVIEW_CAR_LENGTH_M } from './mocks/traffic';
import {
  DEFAULT_PREVIEW_SCENARIO_ID,
  PREVIEW_SCENARIOS,
  SESSION_PREVIEW_SCENARIOS,
  seedScenario,
} from './scenarios';

// The limiter's bit as the pit builder states it. The widgets' own copy is
// declared in the UI layer, which the preview module may not reach into, so the
// two are paired by the scenarios rather than by an import.
const PIT_LIMITER_BIT = 0x10;

/** The sim's dry track, and the top of its wetness scale. */
const DRY_TRACK_WETNESS = 1;
const MAX_TRACK_WETNESS = 7;

/** What the backend reports when nothing is in range on that side. */

const seed = (scenarioId: string) => {
  const store = new RendererCore({ skipInit: true });

  seedScenario(store, scenarioId);

  return store;
};

// The scenario seam is the highest point all four consumers go through, so the
// assertions are about what ends up in the store — never about which builder
// composed it.
describe('fuel scenarios', () => {
  it('opens the pit window and warns', () => {
    const fuel = seed('fuel-pit-window').backendComputed.fuel;

    expect(fuel?.pitWarning).toBe(true);
    expect(fuel?.pitWindowStart).not.toBeNull();
    expect(fuel?.pitWindowEnd).not.toBeNull();
  });

  it('runs the tank short of the finish', () => {
    const fuel = seed('fuel-short').backendComputed.fuel;

    expect(fuel?.shortage).toBeLessThan(0);
    expect(fuel?.lapsRemaining).toBeLessThan(fuel?.lapsToFinish ?? 0);
    expect(fuel?.fuelSavePerLap).toBeGreaterThan(0);
  });

  it('plans a refuel across more than one stop', () => {
    const fuel = seed('fuel-refuel-calc').backendComputed.fuel;

    expect(fuel?.refuelPlan?.stops).toBeGreaterThan(1);
    expect(fuel?.fuelToAddWithBuffer ?? 0).toBeGreaterThan(
      fuel?.fuelToAdd ?? 0
    );
  });

  it('leaves the widget settings alone', () => {
    const store = new RendererCore({ skipInit: true });
    const before = JSON.stringify(store.liveWidgets.widgets);

    seedScenario(store, 'fuel-short');

    expect(JSON.stringify(store.liveWidgets.widgets)).toBe(before);
  });
});

// Flag display is mirrored by the seeding rather than derived: the hold and
// blink reactions never run in a store built with initialisation skipped, so
// what the widgets read is `displayFlags` / `ledDisplayFlag`, not the parse.
describe('flag scenarios', () => {
  const cases: Array<[string, FlagType]> = [
    ['yellow-flag', 'yellow'],
    ['safety-car', 'sc'],
    ['blue-flag', 'blue'],
    ['black-flag', 'black'],
    ['furled-flag', 'furled'],
    ['dq-flag', 'dq'],
    ['green-flag', 'green'],
    ['white-flag', 'white'],
    ['checkered-flag', 'checkered'],
    ['red-flag', 'red'],
    ['meatball-flag', 'meatball'],
    ['debris-flag', 'debris'],
  ];

  for (const [scenarioId, flag] of cases) {
    it(`shows ${flag} for ${scenarioId}`, () => {
      const store = seed(scenarioId);

      expect(store.flags.displayFlags).toContain(flag);
      expect(store.flags.ledDisplayFlag).toBe(flag);
    });
  }

  it('raises nothing but the flag it is named after', () => {
    const store = seed('meatball-flag');

    expect(store.flags.displayFlags).toEqual(['meatball']);
  });

  it('leaves the rest of the base snapshot alone', () => {
    const baseline = seed(DEFAULT_PREVIEW_SCENARIO_ID);
    const black = seed('black-flag');

    expect(black.backendComputed.fuel).toEqual(baseline.backendComputed.fuel);
    expect(black.player.carDynamics).toEqual(baseline.player.carDynamics);
  });
});

// The pit lane's geometry is only ever learned by driving through the pits, so
// without it the lane bar, the pitbox marker and the box countdown draw nothing
// — on the pit line widget and on the race dash alike.
describe('pit scenarios', () => {
  it('puts a recorded lane under the base snapshot', () => {
    const store = seed(DEFAULT_PREVIEW_SCENARIO_ID);

    expect(store.pitServiceWidget.pitLaneLengthM).toBeGreaterThan(200);
    expect(store.pitServiceWidget.pitboxLanePct).toBeGreaterThan(0);
    expect(store.pitServiceWidget.pitboxLanePct).toBeLessThan(1);
  });

  it('rolls the car down the lane towards its stall', () => {
    const store = seed('pit-lane');

    expect(store.player.carStatus?.on_pit_road).toBe(true);
    expect(store.player.hasPitLaneProgress).toBe(true);
    expect(store.player.pitTargetType).toBe('pitbox');
    expect(store.player.pitTargetDistM).toBeGreaterThan(0);
  });

  it('arms the limiter only where the scenario says so', () => {
    const off = seed('pit-lane').player.carStatus?.engine_warnings ?? 0;
    const on = seed('pit-limiter').player.carStatus?.engine_warnings ?? 0;

    expect(off & PIT_LIMITER_BIT).toBe(0);
    expect(on & PIT_LIMITER_BIT).toBe(PIT_LIMITER_BIT);
  });

  it('shows the overspeed gauge with the limiter off', () => {
    const store = seed('pit-over-limit');

    expect(store.pitServiceWidget.isLimiterOn).toBe(false);
    expect(store.session.sessionInfo?.trackPitSpeedLimit).toBe('55 kph');
    expect((store.player.carDynamics?.speed ?? 0) * 3.6).toBeGreaterThan(55);
  });

  it('counts down to the exit once the stall is behind the car', () => {
    const store = seed('pit-over-limit');

    expect(store.player.pitTargetType).toBe('pitExit');
    expect(store.player.pitLaneProgressPct ?? 0).toBeGreaterThan(
      store.pitServiceWidget.pitboxLanePct ?? 1
    );
  });
  it('stops the car in its box with the crew working on it', () => {
    const store = seed('pit-service');
    const service = store.player.pitService;

    expect(store.player.carStatus?.on_pit_road).toBe(true);
    expect(store.player.carDynamics?.speed).toBe(0);
    expect(service?.inPitStall).toBe(true);
    expect(service?.serviceActive).toBe(true);
    expect(service?.towTimeS).toBe(0);
  });

  it('orders every corner and the fuel on the stop it shows', () => {
    const service = seed('pit-service').player.pitService;

    for (const ordered of [
      service?.changeLf,
      service?.changeRf,
      service?.changeLr,
      service?.changeRr,
      service?.addFuel,
    ]) {
      expect(ordered).toBe(true);
    }

    expect(service?.fuelAmount ?? 0).toBeGreaterThan(0);
  });

  it('runs the tow and both repair clocks together', () => {
    const store = seed('pit-tow');
    const service = store.player.pitService;

    expect(service?.towTimeS ?? 0).toBeGreaterThan(0);
    expect(service?.repairLeftS ?? 0).toBeGreaterThan(0);
    expect(service?.optRepairLeftS ?? 0).toBeGreaterThan(0);
    expect(store.player.carDynamics?.speed).toBe(0);
  });

  it('leaves the fuel calculation the baseline holds alone', () => {
    const baseline = seed(DEFAULT_PREVIEW_SCENARIO_ID).backendComputed.fuel;

    for (const scenarioId of ['pit-service', 'pit-tow', 'pit-limiter']) {
      expect(seed(scenarioId).backendComputed.fuel, scenarioId).toEqual(
        baseline
      );
    }
  });
});

// What the two tables are sized against is mostly the snapshot's own: a
// three-class grid, the longest names a driver can carry, and cars sitting in
// their boxes. These assertions are what stop a scenario being written for a
// state the baseline already shows.
describe('the field the baseline already holds', () => {
  const baselineEntries = () =>
    seed(DEFAULT_PREVIEW_SCENARIO_ID).backendComputed.fieldEntries;

  it('fields more than one class', () => {
    const classes = new Set(baselineEntries().map((entry) => entry.carClassId));

    expect(classes.size).toBeGreaterThan(2);
  });

  it('keeps cars without distance in standings and leaves them out of relative', () => {
    const { backendComputed } = seed(DEFAULT_PREVIEW_SCENARIO_ID);
    const missing = backendComputed.fieldEntries.filter(
      (entry) => !entry.isPlayer && entry.relativeLapDist === null
    );
    const relativeCarIndices = new Set(
      backendComputed.relativeEntries.map((entry) => entry.carIdx)
    );

    expect(missing.length).toBeGreaterThan(0);
    expect(missing.some((entry) => relativeCarIndices.has(entry.carIdx))).toBe(
      false
    );
  });

  it('resolves a badge for every class it fields', () => {
    // Every class in the recording is badged by `car_badges.rs`; one that fell
    // back to the car's own name would spill a model name into a column three
    // characters wide.
    const MAX_BADGE_LENGTH = 6;

    for (const entry of baselineEntries()) {
      expect(
        entry.carClassShortName.length,
        `${entry.carClassId} shows ${entry.carClassShortName}`
      ).toBeLessThanOrEqual(MAX_BADGE_LENGTH);
    }
  });

  it('carries the longest name a driver can have', () => {
    // iRacing's own cap. The recorded field reaches it, which is why no
    // scenario stretches names.
    const LONGEST_NAME_LENGTH = 31;
    const longest = Math.max(
      ...baselineEntries().map((entry) => entry.userName.length)
    );

    expect(longest).toBe(LONGEST_NAME_LENGTH);
  });

  it('badges the cars it recorded in their boxes', () => {
    const stopped = baselineEntries().filter(
      (entry) => entry.pitState === 'stall'
    );

    expect(stopped.length).toBeGreaterThan(0);

    for (const entry of stopped) {
      expect(entry.onPitRoad).toBe(true);
    }
  });
});

// The committed snapshot is anonymised down to `flairId: 0`, so the country
// column is the one thing in the two tables that the recording cannot supply.
describe('the driver roster', () => {
  it('gives every driver a country flag to draw', () => {
    const entries = seed('baseline').backendComputed.fieldEntries;

    expect(entries.length).toBeGreaterThan(0);

    for (const entry of entries) {
      expect(entry.flairId).toBeGreaterThan(0);
    }
  });

  it('keeps a car on the same flag across re-seeds', () => {
    const first = seed('baseline').backendComputed.fieldEntries;
    const second = seed('field-close-pack').backendComputed.fieldEntries;
    const flagOf = (entries: typeof first, carIdx: number) =>
      entries.find((entry) => entry.carIdx === carIdx)?.flairId;

    for (const entry of first) {
      expect(flagOf(second, entry.carIdx)).toBe(entry.flairId);
    }
  });
});

// The standings read their gap off `f2Time` and the relative off `estTime`, so
// the close pack is only right if both widgets end up describing the same grid.
// The assertions are about what is in the store, never about how the builder
// composed it.
describe('the team-race scenario', () => {
  it('names the teams only in a team event', () => {
    const teamRace = seed('team-race').session.sessionInfo;
    const baseline = seed('baseline').session.sessionInfo;

    expect(teamRace?.teamRacing).toBe(true);
    expect(baseline?.teamRacing).not.toBe(true);

    const playerCar = teamRace?.cars.find(
      (car) => car.carIdx === teamRace.playerCarIdx
    );

    expect(playerCar?.teamName).toBe('Marble Trace');
  });

  it('reaches the rows through the roster', () => {
    const entries = seed('team-race').backendComputed.fieldEntries;

    expect(entries.length).toBeGreaterThan(0);
    expect(entries.every((entry) => entry.teamName !== '')).toBe(true);
  });

  it('races the whole recorded field, several classes in it', () => {
    const entries = seed('team-race').backendComputed.fieldEntries;
    const classes = new Set(entries.map((entry) => entry.carClassId));

    expect(classes.size).toBeGreaterThan(1);
    expect(
      entries.every((entry) => entry.trackSurface === TrackSurface.OnTrack)
    ).toBe(true);
    expect(entries.map((entry) => entry.position)).toEqual(
      entries.map((_entry, index) => index + 1)
    );
  });
});

describe('the close-pack scenario', () => {
  it('packs the field inside a second', () => {
    const entries = seed('field-close-pack').backendComputed.fieldEntries;
    const gaps = entries
      .slice(1)
      .map((entry, index) => entry.f2Time - (entries[index]?.f2Time ?? 0));

    expect(gaps.length).toBeGreaterThan(0);

    for (const gap of gaps) {
      expect(gap).toBeGreaterThan(0);
      expect(gap).toBeLessThan(1);
    }
  });

  it('spaces the relative from the same gap the standings show', () => {
    const entries = seed('field-close-pack').backendComputed.relativeEntries;
    const playerRow = entries.findIndex((entry) => entry.isPlayer);
    // The row directly above the player's in the strip is the car it is
    // actually racing, and that is the gap the close pack is about.
    const ahead = entries[playerRow - 1];
    const player = entries[playerRow];

    expect(player).toBeDefined();
    expect(ahead).toBeDefined();
    expect(ahead?.relativeLapDist ?? 0).toBeGreaterThan(0);
    expect(
      Math.abs((ahead?.estTime ?? 0) - (player?.estTime ?? 0))
    ).toBeLessThan(1);
  });

  it('runs the whole pack on track and on the same lap', () => {
    const entries = seed('field-close-pack').backendComputed.fieldEntries;
    const laps = new Set(entries.map((entry) => entry.lap));

    // A pack is not a pack with a fifth of it parked or out of the world, which
    // is how the snapshot recorded it.
    for (const entry of entries) {
      expect(entry.onPitRoad).toBe(false);
      expect(entry.lastLapTime).toBeGreaterThan(0);
    }

    expect(laps.size).toBe(1);
  });

  it('orders the standings by position and the relative by track order', () => {
    const store = seed('field-close-pack');
    const standings = store.backendComputed.fieldEntries;
    const relative = store.backendComputed.relativeEntries;

    expect(standings.map((entry) => entry.position)).toEqual(
      standings.map((_entry, index) => index + 1)
    );

    // Nobody is lapped inside a close pack, so track order is running order.
    for (const [index, entry] of relative.slice(1).entries()) {
      expect(entry.position).toBeGreaterThan(relative[index]?.position ?? 0);
    }
  });

  it('leaves the player on the grid it rebuilt', () => {
    const frame = seed('field-close-pack').backendComputed.driverEntries;
    const players = (frame?.entries ?? []).filter((entry) => entry.isPlayer);

    expect(players).toHaveLength(1);
    expect(players[0]?.carIdx).toBe(frame?.playerCarIdx);
  });
});

// The radars draw what the proximity frame says, and every number on it but
// the cars' own positions is derived. These assertions are about what ends up
// in the store — never about how the builder composed it.
describe('traffic scenarios', () => {
  const proximityOf = (scenarioId: string) =>
    seed(scenarioId).backendComputed.proximity;

  it('puts a car alongside on each side', () => {
    const left = proximityOf('traffic-left');
    const right = proximityOf('traffic-right');

    expect(left?.spotterLeft).toBe(true);
    expect(left?.spotterRight).toBe(false);
    expect(left?.radarDistances.leftDist).not.toBeNull();
    expect(left?.radarDistances.rightDist).toBeNull();

    expect(right?.spotterRight).toBe(true);
    expect(right?.spotterLeft).toBe(false);
    expect(right?.radarDistances.rightDist).not.toBeNull();
    expect(right?.radarDistances.leftDist).toBeNull();
  });

  it('fills both sides at once for three wide', () => {
    const proximity = proximityOf('traffic-three-wide');
    const sides = proximity?.nearbyCars.map((car) => car.lateralSide) ?? [];

    expect(proximity?.spotterLeft).toBe(true);
    expect(proximity?.spotterRight).toBe(true);
    expect(new Set(sides)).toEqual(new Set(['left', 'right']));
  });

  it('parks a car on the rear bumper without calling it alongside', () => {
    const proximity = proximityOf('traffic-rear-bumper');
    const car = proximity?.nearbyCars[0];

    expect(proximity?.nearbyCars).toHaveLength(1);
    expect(car?.lateralSide).toBe('center');
    expect(car?.longitudinalDist ?? 0).toBeLessThan(0);
    // Bumper to bumper, which is a clearance of about one car length.
    expect(Math.abs(car?.bumperDist ?? 9)).toBeLessThan(1);
    expect(proximity?.radarDistances.rearDist ?? 9).toBeLessThan(1);
    expect(proximity?.radarDistances.frontDist).toBeNull();
  });

  it('derives every per-car value from the car the scenario stated', () => {
    for (const car of proximityOf('radar-traffic')?.nearbyCars ?? []) {
      expect(car.clearance).toBe(Math.abs(car.longitudinalDist));
      expect(Math.abs(car.bumperDist)).toBe(
        Math.max(0, car.clearance - PREVIEW_CAR_LENGTH_M)
      );

      if (car.bumperDist !== 0) {
        expect(Math.sign(car.bumperDist)).toBe(Math.sign(car.longitudinalDist));
      }
    }
  });

  it('hands the cars over nearest first', () => {
    const clearances =
      proximityOf('close-battle')?.nearbyCars.map((car) => car.clearance) ?? [];

    expect(clearances.length).toBeGreaterThan(1);
    expect([...clearances].sort((first, second) => first - second)).toEqual(
      clearances
    );
  });

  it('never reports a side distance no car on that side backs up', () => {
    for (const scenarioId of [
      'radar-traffic',
      'traffic-left',
      'traffic-right',
      'traffic-three-wide',
      'traffic-rear-bumper',
      'close-battle',
    ]) {
      const proximity = proximityOf(scenarioId);
      const sided = (side: 'left' | 'right') =>
        proximity?.nearbyCars.filter((car) => car.lateralSide === side) ?? [];

      for (const side of ['left', 'right'] as const) {
        const dist =
          side === 'left'
            ? proximity?.radarDistances.leftDist
            : proximity?.radarDistances.rightDist;

        expect(dist === null, `${scenarioId} ${side}`).toBe(
          sided(side).length === 0
        );
      }
    }
  });

  it('keeps the close battle reachable from both directions', () => {
    const cars = proximityOf('close-battle')?.nearbyCars ?? [];

    expect(cars.some((car) => car.longitudinalDist > 0)).toBe(true);
    expect(cars.some((car) => car.longitudinalDist < 0)).toBe(true);
  });
});

// The picker re-seeds the same preview store, so going back to the baseline has
// to undo whatever the previous pick forced — the seed puts back the frames it
// sets, and clears the ones no baseline frame covers.
describe('returning to the baseline', () => {
  it('clears a scenario that was picked before it', () => {
    const store = new RendererCore({ skipInit: true });
    const coach = { advisory: { displayedAdvisory: 'neutral' }, dispose() {} };

    store.widgetInstances.open(
      { core: store, instanceId: 'coach', type: 'coach' },
      () => coach
    );

    seedScenario(store, 'pit-limiter');
    seedScenario(store, 'driving-coach-brake');
    seedScenario(store, 'meatball-flag');
    seedScenario(store, DEFAULT_PREVIEW_SCENARIO_ID);

    expect(store.player.hasPitLaneProgress).toBe(false);
    expect(store.referenceLap.data).toBeNull();
    expect(coach.advisory.displayedAdvisory).toBe('neutral');
    // The snapshot's own flag, not the meatball that was picked over it.
    expect(store.flags.displayFlags).toEqual(
      seed(DEFAULT_PREVIEW_SCENARIO_ID).flags.displayFlags
    );
  });

  it('takes the incident markers back off the map', () => {
    const store = new RendererCore({ skipInit: true });

    seedScenario(store, 'incident-zones');
    seedScenario(store, DEFAULT_PREVIEW_SCENARIO_ID);

    expect(store.backendComputed.incidents?.incidents).toEqual([]);
  });

  it('matches a store that never left it', () => {
    const visited = new RendererCore({ skipInit: true });

    seedScenario(visited, 'red-flag');
    seedScenario(visited, DEFAULT_PREVIEW_SCENARIO_ID);

    const untouched = seed(DEFAULT_PREVIEW_SCENARIO_ID);

    expect(visited.player.carStatus).toEqual(untouched.player.carStatus);
    expect(visited.backendComputed.proximity).toEqual(
      untouched.backendComputed.proximity
    );
  });
});

describe('an unknown scenario', () => {
  it('falls back to the baseline rather than showing nothing', () => {
    const fallback = seed('no-such-scenario').backendComputed.fuel;
    const baseline = seed(DEFAULT_PREVIEW_SCENARIO_ID).backendComputed.fuel;

    expect(fallback).toEqual(baseline);
  });
});

// The delta fields are raw values the sim supplies rather than something this
// app computes, so what a scenario owes the three timing widgets is a
// reference the sim has established and a number on either side of it.
describe('delta scenarios', () => {
  it('renders a delta against the baseline alone', () => {
    const store = seed(DEFAULT_PREVIEW_SCENARIO_ID);

    expect(store.player.lapTiming?.lap_delta_to_best_lap_ok).toBe(true);
    expect(store.player.lapTiming?.lap_best_lap_time).toBeGreaterThan(0);
    expect(store.backendComputed.lapHistory.length).toBeGreaterThan(0);
  });

  it('goes up on the reference', () => {
    const lapTiming = seed('delta-ahead').player.lapTiming;

    expect(getGameDelta(lapTiming, 'personal_best')).toBeLessThan(0);
    expect(getGameDelta(lapTiming, 'session_best')).toBeLessThan(0);
  });

  it('goes down on the reference', () => {
    const lapTiming = seed('delta-behind').player.lapTiming;

    expect(getGameDelta(lapTiming, 'personal_best')).toBeGreaterThan(0);
  });

  it('keeps the readout the same width once the sign appears', () => {
    const ahead = getGameDelta(
      seed('delta-ahead').player.lapTiming,
      'personal_best'
    );
    const behind = getGameDelta(
      seed('delta-behind').player.lapTiming,
      'personal_best'
    );

    expect(formatDelta(ahead)).toHaveLength(formatDelta(behind).length);
  });

  it('banks a personal best the log can star', () => {
    const store = seed('delta-personal-best');
    const [newest, ...older] = store.backendComputed.lapHistory;

    expect(newest.isBest).toBe(true);
    expect(store.backendComputed.lastCompletedLap?.lapNum).toBe(newest.lapNum);
    expect(store.player.lapTiming?.lap_best_lap_time).toBe(newest.lapTime);

    for (const entry of older) {
      expect(entry.isBest).toBe(false);

      if (entry.lapTime !== null) {
        expect(entry.lapTime).toBeGreaterThan(newest.lapTime ?? 0);
      }
    }
  });

  it('shows a banked sector beside one still being driven', () => {
    const lapDelta = seed('sector-in-progress').backendComputed.lapDelta;

    expect(lapDelta?.sectorTimes[0]).not.toBeNull();
    expect(lapDelta?.sectorDeltas[0] ?? 0).toBeLessThan(0);
    expect(lapDelta?.sectorTimes[1]).toBeNull();
    expect(lapDelta?.currentSectorIdx).toBe(1);
  });
});

// The engine panel flashes a cell off a threshold of its own, so what a
// scenario owes it is a reading on the far side of that threshold and a panel
// that is otherwise alive — the recorded snapshot was captured in the garage
// with every pressure and adjustment still at zero.
describe('engine scenarios', () => {
  const OIL_TEMP_WARNING_C = 135;
  const WATER_TEMP_WARNING_C = 120;

  it('runs the oil past the temperature the panel flashes at', () => {
    const carStatus = seed('engine-oil-overheat').player.carStatus;

    expect(carStatus?.oil_temp ?? 0).toBeGreaterThanOrEqual(OIL_TEMP_WARNING_C);
    expect(carStatus?.water_temp ?? 0).toBeLessThan(WATER_TEMP_WARNING_C);
  });

  it('runs the water past its own without taking the oil with it', () => {
    const carStatus = seed('engine-water-overheat').player.carStatus;

    expect(carStatus?.water_temp ?? 0).toBeGreaterThanOrEqual(
      WATER_TEMP_WARNING_C
    );
    expect(carStatus?.oil_temp ?? 0).toBeLessThan(OIL_TEMP_WARNING_C);
  });

  it('stops the engine and drops what the engine was driving', () => {
    const store = seed('engine-stalled');

    expect(store.player.carDynamics?.rpm).toBe(0);
    expect(store.player.carDynamics?.speed).toBe(0);
    expect(store.player.carStatus?.oil_press).toBe(0);
    expect(store.player.carStatus?.voltage ?? 99).toBeLessThan(13);
  });

  it('leaves the panel a reading in every cell', () => {
    for (const scenarioId of [
      'engine-oil-overheat',
      'engine-water-overheat',
      'engine-stalled',
    ]) {
      const carStatus = seed(scenarioId).player.carStatus;

      for (const value of [
        carStatus?.dc_abs,
        carStatus?.dc_brake_bias,
        carStatus?.dc_traction_control,
        carStatus?.dc_throttle_shape,
      ]) {
        expect(value ?? 0, scenarioId).toBeGreaterThan(0);
      }
    }
  });

  it('gives the formula car every adjustment and no ABS', () => {
    const carStatus = seed('engine-formula-car').player.carStatus;

    for (const value of [
      carStatus?.dc_traction_control_2,
      carStatus?.dc_brake_bias_fine,
      carStatus?.dc_peak_brake_bias,
      carStatus?.dc_diff_entry,
      carStatus?.dc_diff_middle,
      carStatus?.dc_diff_exit,
    ]) {
      expect(value).not.toBeNull();
    }

    expect(carStatus?.dc_abs).toBeNull();
  });

  it('gives the prototype ABS, TC2 and the anti-roll bars, and nothing a formula car has', () => {
    const carStatus = seed('engine-gtp-car').player.carStatus;

    expect(carStatus?.dc_abs ?? 0).toBeGreaterThan(0);
    expect(carStatus?.dc_traction_control_2 ?? 0).toBeGreaterThan(0);
    expect(carStatus?.dc_anti_roll_front ?? 0).toBeGreaterThan(0);
    expect(carStatus?.dc_engine_braking).toBeNull();
    expect(carStatus?.dc_peak_brake_bias).toBeNull();
    expect(carStatus?.dc_throttle_shape).toBeNull();
    expect(carStatus?.dc_diff_middle).toBeNull();
  });

  it('leaves the GT3 the four adjustments it has and nothing else', () => {
    const carStatus = seed('engine-gt3-car').player.carStatus;

    expect(carStatus?.dc_abs ?? 0).toBeGreaterThan(0);
    expect(carStatus?.dc_diff_entry).toBeNull();
    expect(carStatus?.dc_traction_control_2).toBeNull();
  });

  it('keeps the baseline flag on screen beside the panel', () => {
    expect(seed('engine-oil-overheat').flags.displayFlags).toEqual(
      seed(DEFAULT_PREVIEW_SCENARIO_ID).flags.displayFlags
    );
  });
});

// Which of the two readouts the timer draws is decided by the session entry
// rather than by the clock, so a timing scenario is only right if the frame and
// the entry describe the same session.
describe('timing scenarios', () => {
  const currentSession = (store: RendererCore) => {
    const sessionNum = store.session.session?.session_num ?? 0;

    return store.session.sessionInfo?.sessions[sessionNum] ?? null;
  };

  const clockOf = (store: RendererCore) => {
    const session = currentSession(store);

    return resolveSessionClock(
      store.session.session?.session_time_remain ?? null,
      store.session.session?.session_time ?? null,
      isLapLimitedSession(session?.sessionLaps, session?.sessionType)
    );
  };

  it('counts the last minute of a timed race down', () => {
    const store = seed('timer-final-minute');
    const clock = clockOf(store);

    expect(clock.isCountdown).toBe(true);
    expect(clock.seconds).toBeGreaterThan(0);
    expect(clock.seconds).toBeLessThan(60);
  });

  it('gives a lap-limited race no clock to count down', () => {
    const store = seed('timer-lap-limited');
    const session = currentSession(store);
    const clock = clockOf(store);

    expect(
      isLapLimitedSession(session?.sessionLaps, session?.sessionType)
    ).toBe(true);
    expect(clock.isCountdown).toBe(false);
    // Counting up from the elapsed time, never the zero a session that has run
    // out would show.
    expect(clock.seconds).toBeGreaterThan(0);
  });

  it('states a lap limit the footer can print', () => {
    const store = seed('timer-lap-limited');
    const session = currentSession(store);

    expect(
      resolveSessionLaps(
        session?.sessionLaps,
        store.session.session?.session_time_remain ?? null,
        11,
        90
      )
    ).toBe('25');
  });

  it('runs both on a session that has not ended', () => {
    for (const scenarioId of ['timer-final-minute', 'timer-lap-limited']) {
      const store = seed(scenarioId);

      expect(
        isSessionEnded(store.session.session?.session_state ?? null),
        scenarioId
      ).toBe(false);
      expect(currentSession(store)?.sessionType, scenarioId).toBe('Race');
    }
  });
});

describe('weather scenarios', () => {
  it('declares the track wet with rain falling', () => {
    const environment = seed('rain').environment.environment;

    expect(environment?.weatherDeclaredWet).toBe(true);
    expect(environment?.precipitation ?? 0).toBeGreaterThan(0);
    expect(environment?.trackWetness ?? 0).toBeGreaterThan(DRY_TRACK_WETNESS);
  });

  it('tops out the wetness scale in heavy rain', () => {
    const heavy = seed('heavy-rain').environment.environment;
    const rain = seed('rain').environment.environment;

    expect(heavy?.trackWetness).toBe(MAX_TRACK_WETNESS);
    expect(heavy?.precipitation ?? 0).toBeGreaterThan(rain?.precipitation ?? 0);
  });

  it('leaves the baseline track dry', () => {
    const environment = seed(DEFAULT_PREVIEW_SCENARIO_ID).environment
      .environment;

    expect(environment?.weatherDeclaredWet).toBe(false);
  });
});

// The standings footer prints the incident count and, where the session caps
// them, the limit beside it — the widest the badge ever gets, and the only
// state that turns it red.
describe('incident scenarios', () => {
  it('runs the player up against a stated limit', () => {
    const store = seed('incident-limit');
    const incidents =
      store.backendComputed.driverIdentities.find((entry) => entry.isPlayer)
        ?.incidents ?? 0;
    const limit = store.session.sessionInfo?.incidentLimit ?? null;

    expect(limit).not.toBeNull();
    expect(incidents).toBeGreaterThan(0);
    expect(isNearIncidentLimit(incidents, limit)).toBe(true);
  });

  it('states a penalty the player is about to earn', () => {
    const store = seed('incident-limit');
    const incidents =
      store.backendComputed.driverIdentities.find((entry) => entry.isPlayer)
        ?.incidents ?? 0;
    const sessionInfo = store.session.sessionInfo;
    const status = getIncidentPenaltyStatus(incidents, {
      initial: sessionInfo?.incidentPenaltyInitial ?? null,
      subsequent: sessionInfo?.incidentPenaltySubsequent ?? null,
      limit: sessionInfo?.incidentLimit ?? null,
    });

    expect(status?.served).toBeGreaterThan(0);
    expect(isNearIncidentPenalty(incidents, status)).toBe(true);
  });

  it('leaves the baseline uncounted', () => {
    const store = seed(DEFAULT_PREVIEW_SCENARIO_ID);
    const incidents =
      store.backendComputed.driverIdentities.find((entry) => entry.isPlayer)
        ?.incidents ?? 0;

    expect(incidents).toBe(0);
  });
});

// The map reads both of these off the per-car arrays and the roster rather than
// off a driver entry, so the assertions follow the same two channels.
describe('track scenarios', () => {
  it('puts a safety car on the roster and on the lap', () => {
    const store = seed('pace-car-on-track');
    const paceCar = store.session.sessionInfo?.cars.find(
      (entry) => entry.carIdx === PACE_CAR_IDX
    );

    expect(paceCar?.isPaceCar).toBe(true);
    expect(
      store.cars.carPositions?.car_idx_lap_dist_pct[PACE_CAR_IDX] ?? 0
    ).toBeGreaterThan(0);
    expect(store.backendComputed.paceCarPhaseOf(PACE_CAR_IDX)).toBe('onTrack');
  });

  // The recorded roster carries the sim's own pace car, parked off the world
  // where nothing draws it. What the scenario adds is one the map can show.
  it('leaves the baseline with nothing at the preview index', () => {
    const store = seed(DEFAULT_PREVIEW_SCENARIO_ID);

    expect(
      store.session.sessionInfo?.cars.some(
        (entry) => entry.carIdx === PACE_CAR_IDX
      )
    ).toBe(false);
  });

  it('marks one incident still live and one already cleared', () => {
    const incidents =
      seed('incident-zones').backendComputed.incidents?.incidents;

    expect(incidents?.some((point) => point.isActive)).toBe(true);
    expect(incidents?.some((point) => !point.isActive)).toBe(true);
  });
});

// Pairs the registry and the manifests in both directions, the way the widget
// catalog and widget registry tests already pair two globs.
describe('scenario declarations', () => {
  const declared = new Map<string, string>();

  for (const manifest of WIDGETS) {
    for (const scenarioId of manifest.previewScenarios ?? []) {
      declared.set(scenarioId, manifest.id);
    }
  }

  it('declares only scenarios the registry ships', () => {
    const shipped = new Set(PREVIEW_SCENARIOS.map((scenario) => scenario.id));

    for (const [scenarioId, widgetId] of declared) {
      expect(shipped, `${widgetId} declares ${scenarioId}`).toContain(
        scenarioId
      );
    }
  });

  // A session scenario belongs to the whole canvas, so no manifest declares it
  // and the pairing has to let it through rather than read it as an orphan.
  it('ships only scenarios some widget declares', () => {
    for (const scenario of PREVIEW_SCENARIOS) {
      if (
        scenario.id === DEFAULT_PREVIEW_SCENARIO_ID ||
        scenario.scope === 'session'
      ) {
        continue;
      }

      expect(
        declared.has(scenario.id),
        `no widget declares ${scenario.id}`
      ).toBe(true);
    }
  });

  it('never declares the same scenario twice in one manifest', () => {
    for (const manifest of WIDGETS) {
      const scenarios = manifest.previewScenarios ?? [];

      expect(new Set(scenarios).size, manifest.id).toBe(scenarios.length);
    }
  });
});

// The layout editor seeds the whole canvas at once, so its moments are stated
// once and offered only there.
describe('session scenarios', () => {
  const sessionScenarios = PREVIEW_SCENARIOS.filter(
    (scenario) => scenario.scope === 'session'
  );

  it('ships the six moments a layout is arranged against', () => {
    expect(sessionScenarios.map((scenario) => scenario.id)).toEqual([
      'session-green',
      'session-traffic',
      'session-yellow',
      'session-pit-stop',
      'session-rain',
      'session-finish',
    ]);
  });

  it('offers the editor its moments behind the baseline', () => {
    expect(SESSION_PREVIEW_SCENARIOS[0]?.id).toBe(DEFAULT_PREVIEW_SCENARIO_ID);
    expect(SESSION_PREVIEW_SCENARIOS).toHaveLength(sessionScenarios.length + 1);
  });

  it('never offers a session moment on a widget picker', () => {
    const declared = new Set(
      WIDGETS.flatMap((manifest) => manifest.previewScenarios ?? [])
    );

    for (const scenario of sessionScenarios) {
      expect(declared.has(scenario.id), scenario.id).toBe(false);
    }
  });

  it('waves the green with the field running and a clock left', () => {
    const store = seed('session-green');

    expect(store.player.carStatus?.flags.green).toBe(true);
    expect(store.session.session?.session_time_remain ?? 0).toBeGreaterThan(0);
    expect(store.backendComputed.relative?.entries.length ?? 0).toBeGreaterThan(
      1
    );
  });

  it('packs the field and fills the radar at once', () => {
    const store = seed('session-traffic');
    const nearby = store.backendComputed.proximity?.nearbyCars ?? [];

    expect(nearby.length).toBeGreaterThan(2);
    const radar = store.backendComputed.proximity?.radarDistances;

    expect(radar?.leftDist).not.toBeNull();
    expect(radar?.rightDist).not.toBeNull();
    expect(radar?.rearDist).not.toBeNull();
    expect(radar?.frontDist).not.toBeNull();
  });

  it('runs the caution at pace-car speed', () => {
    const store = seed('session-yellow');

    expect(store.player.carStatus?.flags.caution).toBe(true);
    expect(store.player.carDynamics?.speed ?? 0).toBeGreaterThan(0);
    expect(store.player.carDynamics?.speed ?? 0).toBeLessThan(
      seed('session-green').player.carDynamics?.speed ?? 0
    );
  });

  it('stands the car in the box with the order being served', () => {
    const store = seed('session-pit-stop');

    expect(store.player.pitService?.inPitStall).toBe(true);
    expect(store.player.pitService?.serviceActive).toBe(true);
    expect(store.backendComputed.fuel?.pitWarning).toBe(true);
  });

  it('wets the track without dropping the green', () => {
    const store = seed('session-rain');

    expect(store.environment.environment?.weatherDeclaredWet).toBe(true);
    expect(store.player.carStatus?.flags.green).toBe(true);
  });

  it('runs the clock out under the checkered', () => {
    const store = seed('session-finish');

    expect(store.player.carStatus?.flags.checkered).toBe(true);
    expect(store.session.session?.session_time_remain).toBe(0);
  });
});
