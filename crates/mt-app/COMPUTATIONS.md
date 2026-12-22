# Native computations

Use `Demand.products` with `Products::default().with(ProcessorId::DriverEntries)` and chain additional processors. Read `batch.view.computed` after each delivery. A missing snapshot means the session or source is unavailable, or this screen requested no computations. Read all matching outputs for TrackShape because recording, completed geometry and pit markers can coexist. Each screen gets its own selection of shared blocks.

The iRacing adapter provides the same capability flags as the Tauri source. No other adapter is enabled here. The owner merges the source group and updates the grid, identities and active reference before sequential execution. The processors read one immutable context. Relative reuses the standings history when both capabilities exist. Rating projections and relative sorting run only on demand. A completed lap affects the active reference on the next tick. The last stage joins the first roster record for each slot, drops unknown rows and derives table summaries. No user units or rounding are applied.

## Feature matrix

Rows follow registry order. All require a parsed session. A gate names an additional adapter capability. Missing optional readings remain absent. An empty table is a valid result.

| Product       | Inputs and gate                                                     | What a widget gets                                                                                      | Origin                                |
| ------------- | ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- | ------------------------------------- |
| Coach         | Reference, lap position, driver controls and dynamics               | Advice or inactive reason                                                                               | Computed                              |
| CornerSpeeds  | Lap position and speed, optional reference                          | Entry, apex and exit in m/s, highlighted point and target state within 5 km/h                           | Measured or reference-derived         |
| Fuel          | Fuel gate, status, timing, flags and fuel configuration             | Consumption, stint and race projections                                                                 | Estimated                             |
| LapDelta      | Sectors gate, timing and status                                     | Delta, sector index, times and deltas in seconds                                                        | Computed                              |
| LapLog        | Lap counter, current, previous and best times                       | Lap history, missing times and last completion                                                          | Computed                              |
| PaceCar       | Pace car slots, surface, pacing, flags and simulation time          | Phases by slot and any on track                                                                         | Inferred                              |
| PitStops      | Pit road flag, service and time                                     | Player stop history when pit road is known                                                              | Computed                              |
| Proximity     | Radar gate, lap distances, pit flags, car and track length, spotter | Neighbours, estimated gaps in metres and spotter sides                                                  | Measured calls and estimated geometry |
| Incidents     | Standings gate, surface, lap distances and simulation time          | Confirmed and lingering markers                                                                         | Estimated                             |
| ReferenceLap  | Track, car, lap timing, dynamics and inputs                         | Last accepted lap when recorded                                                                         | Computed                              |
| Relative      | Relative gate, roster, grid, progress and timing                    | Sorted joined rows, player index and map positions                                                      | Computed, rival speed estimated       |
| DriverEntries | Standings gate, roster, grid, progress and timing                   | Official and live order, classes, leader lap, minimum positive best time, pit losses and rating changes | Computed, rating and losses estimated |
| SafetyRating  | Standings gate, incidents, laps, track and licence                  | Rating forecast                                                                                         | Estimated                             |
| TrackShape    | Track, lap position, motion and pit state                           | Recording progress, shape, pit markers and map positions                                                | Computed shape and measured positions |

Stateful histories advance without screens. Proximity runs on demand. The incident algorithm expects one sample per 100 ms of simulation, so repeated frames in the same interval hold the result. Skipped intervals are never filled with invented samples. The other processors run on source frames. The display scheduler only gates publication. Driver identity changes reset personal analysis. Changing the player entry also resets lap, fuel and stop history. Native track geometry integrates simulation time. Confirmed team entries retain field and lap history. Slot reuse clears the old car’s standings, speed, pit and incident state. New session generations, including rewinds, start with a fresh registry. Camera changes keep the player as reference per [issue 789](https://github.com/mvoof/Marble-Trace/issues/789).

## Repeatable checks

Run `cargo test -p mt-telemetry --test native` for small fixtures covering two classes across the line, a camera switch, a team handover, switching entries, pit slot reuse, missing measurements, pauses and late subscriptions. The finish latch, lapped field and pit timing fixtures live under `mt-computations/src/field`. These test inputs are independent of widget preview data.

For local v1 recordings use PowerShell in the repository root.

```powershell
$env:MT_TEST_TAPE = 'D:/tapes/session-1792511751.tape.jsonl.gz'
$env:MT_TEST_FRAMES = '400'
cargo test --locked -p mt-app --test computations -- --ignored --nocapture
$env:MT_TEST_TAPE = 'D:/tapes/session-1791104931.tape.jsonl.gz'
$env:MT_TEST_FRAMES = '1500'
cargo test --locked -p mt-app --test computations -- --ignored --nocapture
```

The comparator aligns inputs, generation resets and incident sample times. It runs the legacy registry tiers on matched frames and compares the debug representation of each emitted result. It does not compare the wall-clock delivery schedule, disk writes or rendering. These prefixes exercise pit road, a line crossing at 7331 ms, multiple classes and a rewind at 14959 ms. Neither prefix produced a new reference lap. Long recordings, live driver swaps, costs at race load and restoration from disk need separate checks.
