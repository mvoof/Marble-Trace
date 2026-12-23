# Standings reference for GPUI

Source revision `e255d6588c4b99da63513fa9bc6efbaae41efa6c`, Windows 11 Pro 10.0.26300, 96 DPI (100%), English UI, 1280 × 800 client area. Static preview frame at t = 0. No recording or live sim input. The [desktop JSON fixtures](../../../apps/desktop/assets/standings/) supply the display data. Original screenshots are available in Git at `cac834ec5`.

| Capture                   | PNG physical px | Header + labels | Rows       | Footer y / height |
| ------------------------- | --------------- | --------------- | ---------- | ----------------- |
| Default                   | 1002 × 496      | 33 + 26         | 16 × 25    | 463 / 33          |
| MinimalColumns            | 460 × 496       | absent          | 17 × 25    | 435 / 61          |
| WithAllColumns            | 970 × 496       | 33 + 26         | 16 × 25    | 463 / 33          |
| Tauri Widgets → Standings | 672 × 344       | 24.22 + 19.86   | 15 × 17.30 | 320.40 / 22.84    |

Each matching JSON records panel-relative [x, y, width, height] in CSS pixels after scaling. PNG crops round outwards. The minimal panel spans 459 px at a fractional origin. Tauri scales its 974 × 500 preview inside the settings window. Its checkerboard and the Storybook background are already composited. Compare text baselines and bounds separately from edge pixels. Fractional scaling softens strokes in WebView2 and antialiasing can produce colored fringes around white glyphs. Inter 800 at 13 px for names and JetBrains Mono 800 at 12 px for car numbers are measured before transforms.

Read rows in array order. Player #22 is P19, eighth in GR86. The preview uses a 0.4 s gap and Storybook uses 1.8 s. The stories request 1010 × 500 with seeded data in [StandingsWidget.stories.tsx](../../../src/widgets/standings/StandingsWidget.stories.tsx). The grid gives unscaled track widths. Cells follow this order.

- WithAllColumns and Tauri show position, number, change, driver, SR, iRating, iRating change, laps, gap, interval, last, delta, best, brand and tire.
- Default adds the country flag before driver. The empty cell uses the row's flag code.
- MinimalColumns keeps position, number, driver, last and best. Its footer wraps.

Class color, radio and player markers are per row. Names are replaced in the rendered DOM with Driver plus car number before capture. The script checks row bounds and exports only selected fields. Its React development tree lookup depends on this revision.

## Reproduce

Use two terminals in a clean checkout of the source revision with npm dependencies installed. Start Storybook with `npm run storybook -- --no-open --port 6012`. Start the separate Tauri profile in PowerShell.

```powershell
'{"identifier":"dev.marbletrace.reference02"}' | Set-Content -Encoding ascii .reference02.json
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9337'
npm run tauri:dev -- --config .reference02.json
```

Connect [Tauri MCP](../../agents/mcp-setup.md) with driver_session on 9223. Open Widgets then Standings in main. Leave the pointer outside the table. From this directory in the GPUI checkout run `node capture.mjs` with Edge installed. It overwrites the four JSON fixtures and creates temporary PNGs here, using CDP for the running WebView2 and Playwright for isolated Storybook stories. Reload the preview to restore names. Stop both servers and remove the temporary config after capture. Tauri dev regenerates TypeScript contracts in the source checkout.

For repeatability compare parsed JSON across runs, since repository formatting can change whitespace. On the capture machine two consecutive runs also produced identical PNG hashes.
