# Proximity Radar layout proof

Run `npm run gpui:dev -- 0 radar live` from the repository root. Replace live with a frame number to pause. Append 0.5 for 90 logical pixels or 1.2 for 216. The default is 180. Exit with q and Enter. No profile or simulator is needed.

## Evidence for 09

Windows build 26300, RTX 4070, driver 621.47, 3440 × 1440 primary client. Inter 600 and 700 are static instances of public/fonts/inter-latin-wght-normal.woff2. Each sheet reads left to right, five frames per row. The last cell repeats frame 0. Black and white are real backgrounds behind the transparent GPUI window. Captures include a three-pixel margin.

| Windows | Dark                 | Light                | 90 logical px      | 216 logical px     |
| ------- | -------------------- | -------------------- | ------------------ | ------------------ |
| 96 DPI  | [180](96-black.png)  | [180](96-white.png)  | [90](96-0.5.png)   | [216](96-1.2.png)  |
| 120 DPI | [225](120-black.png) | [225](120-white.png) | [112](120-0.5.png) | [270](120-1.2.png) |

Widths and heights matched at all sizes. At 125%, GPUI rounded the 112.5-pixel layout down to 112. At 96 DPI on frame 0, the plate sample at crop (110,52) was RGB (8,9,11) on black and (123,124,126) on white, giving 55% opacity. At (93,4) the rim over the plate gave 65% including the plate. Frame 12 contained only background. Frames 10, 11 and the final 0 matched the first 0 exactly on both backgrounds at both DPIs.

[Input and rendering](../../../apps/desktop/src/radar.rs) use a 10 m range, 3.4 m side offset and 4.4 × 1.8 m bodies. Positive offsets are ahead. Times are actual GPUI update logs in milliseconds.

| Frame | 96 DPI | 120 DPI | Reference or stimulus                                                                 |
| ----- | ------ | ------- | ------------------------------------------------------------------------------------- |
| 0     | 0      | 0       | [NoCars](no-cars.png), drag mode                                                      |
| 1     | 1015   | 1001    | [CarsBothSides](cars-both-sides.png), left +0.6, right −0.4                           |
| 2     | 2011   | 2010    | [Surrounded](surrounded.png), grid off, left +1.6 and −2.1, right +0.9, rear −7.8     |
| 3     | 3003   | 3003    | [QueueAlongside](queue-alongside.png), right +0.5 and −5.5, one beam                  |
| 4     | 4015   | 4011    | [PaceFormation](pace-formation.png), +6.5 and −6.4, other column omitted, no warnings |
| 5     | 5011   | 5011    | [TwoCarsOneSide](two-cars-one-side.png), left +0.4 and +1.1 collapse                  |
| 6     | 6003   | 6005    | Right +0.5 remains through 9. Front +9, fading beam                                   |
| 7     | 7009   | 7001    | Front +10, clipped body                                                               |
| 8     | 8000   | 8010    | Front +15, marker only                                                                |
| 9     | 9010   | 9003    | Front +15.1, marker gone                                                              |
| 10    | 10002  | 10014   | Traffic clears                                                                        |
| 11    | 11011  | 11010   | Empty during hide delay                                                               |
| 12    | 12004  | 12004   | Hidden after two seconds                                                              |
| 13    | 13013  | 13014   | [Tauri Radar traffic](tauri.png), same as 2 with grid                                 |
| 0     | 14007  | 14009   | Empty again                                                                           |

## Comparison

Reference revision e255d6588. Run Storybook on port 6012 and open Widgets / ProximityRadarWidget at 100%. The 180 × 180 story canvases have a white backing and no outer plate. For the complete frame follow the [isolated Tauri instructions](../standings/README.md#reproduce) with identifier dev.marbletrace.reference04. Open Widgets → Proximity Radar through the main WebView2 session on 9223. The captured canvas is 176 × 176 inside its frame on the checkerboard. Tauri shows the same left overlap, rear label over the car and red right warning. Differences include text hinting, dash phase and edge antialiasing.

The proof builds a fresh vector scene in Rust and composites it with resvg into one GPUI RenderImage per frame and physical size. This avoids additive alpha across overlapping GPUI primitives. The source PNGs are evidence only. Keep the BGRA conversion when uploading to GPUI. Recheck the cost before using this path at telemetry rates. The one-second fixtures script the visibility delay, use fixed roster text metrics and omit the settings runtime. Full store behavior, arbitrary labels and settings belong to 49. No game or live telemetry was tested.
