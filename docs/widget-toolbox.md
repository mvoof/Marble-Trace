# The widget toolbox — what already exists

The answer to "does this already exist?", read rather than grepped.

Every module under `src/shared/lib/`, every component under `src/shared/ui/` and
every hook under `src/shared/hooks/` is listed here with one line saying when to
reach for it. The list is checked by `src/docs/widget-toolbox.test.ts`: a module in
the tree and not on this page fails `npm test`, so the page cannot quietly go
stale. What the line beside an entry _says_ is written by hand and is the whole
value of the page — nothing can infer it, and nothing tests it.

Read this at step 4 of [the route](widget-authoring.md), before writing a helper.

---

## Where a new helper belongs

The rule is [`rules/widgets.md` → Where a file lives](rules/widgets.md#where-a-file-lives), in one sentence:
**a file sits next to its lowest consumer, and moves down a layer only when its
consumers sit in different slices.**

| Consumers                               | Goes in                                                                                           |
| --------------------------------------- | ------------------------------------------------------------------------------------------------- |
| One widget                              | its slice, `src/widgets/<name>/` — `*-utils.ts`, its own hook, sub-components, its settings panel |
| Several widgets around one shared store | that store's folder — `src/features/<name>/` if it has actions, else `src/entities/<name>/`       |
| Two or more slices, pure                | `src/shared/lib/`                                                                                 |
| Two or more slices, renders             | `src/shared/ui/`                                                                                  |
| Two or more slices, touches DOM         | `src/shared/hooks/`                                                                               |
| One non-widget owner                    | beside that owner (`entities/layout/…`, `app/windows/main/…`), never `src/shared/lib/`            |

A widget never imports from another widget's slice — the lint refuses it — so a
second consumer moves the file down. `src/shared/lib/` is grouped by **domain,
not by kind** — one file per subject, never a `constants/` or `formatters/`
bucket. A new helper joins the file whose subject it shares; a new file needs a
subject none of the existing ones covers.

A helper that gains a second consumer moves down; one that loses it moves back
into the widget's slice.

---

## `src/shared/lib/` — pure helpers

No stores, no Tauri, and no React beyond `store-context.ts`'s one
`createContext`. Importable from any layer.

| Module                     | Reach for it when                                                                                                                                                                                                                    |
| -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `animation.ts`             | You need the FLIP row-move duration (`MOVE_DURATION_MS`) on both sides of an animation — the hook that plays it and the store that has to know when it ends.                                                                         |
| `canvas.ts`                | Drawing on a canvas or an SVG: car-dot geometry and shape-per-class, `resizeCanvasToDpr`, `fillFixedDigits`/`strokeFixedDigits`/`measureFixedDigits` for a readout that must not shuffle, cell dividers, scroll-thumb metrics.       |
| `car-signals.ts`           | Anything RPM, steering or engine warning: shift thresholds, RPM zone state and its colors, steering angle in degrees, normalized steering, the pit limiter bit.                                                                      |
| `chart-viewport.ts`        | (main window only.) One view over a lap shared by charts and a map: the stretch shown, the cursor and the gesture, with pure zoom, pan and frame helpers.                                                                            |
| `class-names.ts`           | Joining a component's class names where some are conditional: `cx(styles.row, isPlayer && styles.player)`. In a hot write, a state is a `data-*` attribute instead (`shared/ui/live`).                                               |
| `colors.ts`                | Turning data into a color: class color parsing, contrast text color, sector colors, air and track temp colors, the player-row style.                                                                                                 |
| `deep-merge.ts`            | Reading stored overrides back over shipped defaults (`mergeWithDefaults`) — what a widget record and the app settings both do on load.                                                                                               |
| `delta-utils.ts`           | Formatting or classifying a lap delta: `formatDelta`, gauge ranges, ahead/behind state, sector times and sector deltas, the sim's own delta fields and their `_ok` flags.                                                            |
| `driver.ts`                | Anything about a driver or their car identity: name abbreviation and splitting, car number, iRating, brand, incident limits, flag bits, class SoF, the relative gap to the player (`computeRelativeGap`).                            |
| `finish-text.ts`           | (main window only.) A session's finish as the driver reads it: `P14 / 48`, `P6` with the field unknown, `null` without a finish.                                                                                                     |
| `moved-before.ts`          | Applying a drag-and-drop move to a list: the item at one index put before another (`movedBefore`), the list's length putting it last — what `usePointerReorder` reports.                                                             |
| `qualifying-visibility.ts` | Honouring a widget's "show in qualifying" setting (`never` / `auto`) — the shared rule behind that switch.                                                                                                                           |
| `remote-screen.ts`         | Anything about remote screens as monitors: telling a remote monitor from a display, presets, bounds placement, slugs.                                                                                                                |
| `screen-pages.ts`          | Default and starting pages, widget page ownership, and circular page navigation.                                                                                                                                                     |
| `store-context.ts`         | Giving a store its own React context and hook (`createStoreContext`), beside the store; the window's provider in `app/store-providers.tsx` fills it.                                                                                 |
| `telemetry-format.ts`      | Rendering a raw SI number for the driver in their unit system: speed, temperature, fuel, distance (`widgetDistanceUnit` for the `m`/`ft` a widget prints) — and converting back.                                                     |
| `timer-utils.ts`           | Clocks and session state: wall clock, sim date and time, session ended / race started, lap-limited vs timed, the session clock, `splitTime`.                                                                                         |
| `weather-utils.ts`         | Weather rendering: wind color and bearing, track wetness, and the 0..1 fractions the gauges are drawn from.                                                                                                                          |
| `widget-settings-dsl.ts`   | Describing a widget's settings once, in its `settings-schema.ts`: `bool` / `num` / `choice` / `color` / `numRecord` / `order` / `nullable` → `defineSettings` gives the type, the defaults, the load check and the panel rows' data. |

---

## `src/shared/contracts/` — generated from Rust

**Never edit these** — change the Rust declaration and regenerate
(`docs/rules/backend.md`). Importable from any layer.

| Module                    | Reach for it when                                                                                                                                                                                                 |
| ------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `backend-constants.ts`    | You need a backend default as a compile-time literal (pit warning laps, fuel window bounds, default car length, default class color). **Generated from Rust — never edit.**                                       |
| `backend-events.ts`       | You need a `sim://…` or `chat://…` event name. **Generated from Rust — never edit**; `shared/api/sim-events.ts` re-exports these and adds the frontend-only ones.                                                 |
| `hotkey-actions.ts`       | You need the bindable action list, its ids, labels or default keys. **Generated from Rust — never edit**; the backend dispatches the keys, `features/hotkey-bindings/` builds the settings UI's registry from it. |
| `telemetry-event-bits.ts` | You need the demand mask: the bit of each gated bundle field (`carDynamics`, `coach`, …), as declared in a manifest's `telemetryEvents`. **Generated from Rust — never edit.**                                    |

---

## Beside the shared widget stores — helpers of one feature

Read by one feature's store and its widgets, nowhere else.

| Module                                 | Reach for it when                                                                                                                                                                |
| -------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `entities/radar/radar-constants.ts`    | Radar geometry (car width, corner radius, lateral offset) and the gap-to-color ramps used by every proximity view.                                                               |
| `entities/radar/radar-scope-utils.ts`  | Drawing the radar scope: car geometry, threat colours, grid, beam and background textures — read by the proximity radar; the radar settings panel takes its range rings from it. |
| `entities/incidents/flag-zones.ts`     | Incident and flag zones on a track line: computing them, measuring them, splitting one across start/finish, projecting one into a window.                                        |
| `features/pit-service/pit-approach.ts` | The pit lane as a measured leg: metres to the pit entry line, and the view the approach rail is drawn from — fill, braking cue, urgency.                                         |
| `features/pit-service/pit-tires.ts`    | The four corners of a tire order: which ones the sim has checked, the pressure ordered for each, and which are worn past a threshold.                                            |

---

## `src/shared/ui/` — components used by two or more widgets

| Component           | Reach for it when                                                                                                                                                                                                                                                                                                                                                                  |
| ------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `CardGrid`          | (main window only.) Laying a page section's cards side by side, growing to fill the row (one card takes it all, three only in a wide window); a `SettingsCard` with `wide` takes a row of its own.                                                                                                                                                                                 |
| `CarDot`            | Drawing a car marker on a map or a radar — class color, shape per class, contrast label, plus the chevron and crown markers.                                                                                                                                                                                                                                                       |
| `CountryFlag`       | Showing a driver's flag from a country code; `driver-flair.ts` beside it maps an iRacing flair id to the code.                                                                                                                                                                                                                                                                     |
| `DriverFlagBadge`   | Showing a waved flag against a driver — blue, meatball, black.                                                                                                                                                                                                                                                                                                                     |
| `ErrorBoundary.tsx` | Wrapping a subtree that may throw, so one widget cannot take the overlay down with it.                                                                                                                                                                                                                                                                                             |
| `FinishLine`        | Drawing the start/finish line on a track map: a checkered bar across the track, sized from the track's width so it reads the same on any map's scale.                                                                                                                                                                                                                              |
| `FixedDigits`       | A number that changes while the driver reads it — every digit in a cell of the same width, so nothing beside it shifts. `tabular-nums` fixes the digits but not a sign or separator beside them.                                                                                                                                                                                   |
| `live`              | Writing a hot value from `useReactiveDomWrite`: `useLiveParts` names the nodes (no `querySelector` in a frame) and writes text, `data-*` states, styles and classes only when they changed; `LiveText` is one value in one node. Read [rendering.md](rendering.md) first.                                                                                                          |
| `LapChart`          | (main window only.) A distance chart of laps on uPlot: lines in the laps' colours, a shared cursor across charts with one `syncKey`, a plaque of values by the cursor written in uPlot's own hook. Used by the lap analysis.                                                                                                                                                       |
| `NoDataPlaceholder` | The widget has nothing to show yet — the standard "NO DATA" plate instead of an empty box.                                                                                                                                                                                                                                                                                         |
| `PaceCarMarker`     | Drawing the pace car on a track line or map.                                                                                                                                                                                                                                                                                                                                       |
| `ReservedSlot`      | (in `src/entities/app-settings/`: it reads the app settings store.) Holding the height a block will occupy while it is absent, so placing the widget in the editor shows its real size.                                                                                                                                                                                            |
| `ScrollIndicator`   | A list is taller than its window — the thumb, driven by `scrollThumbFor` in `canvas.ts`.                                                                                                                                                                                                                                                                                           |
| `PageTitle`         | (main window only.) A main-window page's title row — the name, a muted note beside it, actions at the right. `SectionedPage` draws it for its sections; a page without sections draws it itself.                                                                                                                                                                                   |
| `SectionedPage`     | (main window only.) A page of the main window with more than one section — the inner menu and the active section; see [rules/frontend-style.md](rules/frontend-style.md) → Main window pages.                                                                                                                                                                                      |
| `SettingsCard`      | (main window only.) A main-window card — the title in a strip across its top, the content below; pages in `pages/` and main-window features use it, not widgets.                                                                                                                                                                                                                   |
| `StatChip`          | A reading as a lead in its color and a value on a dark ground — the timing tables, their bars, SR/iR and pit badges. Tones, `sm`/`md` size, and a `look` that sets the whole style — `reading` (label on a deep shade + value, framed), `state` (label alone, unframed), `mark` (bright frame), `vivid` (full fill), `plain`. Pick a look; never restyle a chip in a widget's CSS. |
| `TireBadge`         | Showing a tire compound.                                                                                                                                                                                                                                                                                                                                                           |
| `Toolbar`           | (main window only.) A page's tool bar — `ToolbarButton` (icon, a label that collapses when short of room, toggle and picker states), `ToolbarPopover` (a menu or panel under its trigger), `ToolbarMenuItem` (one row of that menu); `ToolbarCompactContext` turns the bar to icons only. The layout editor and the widget preview use it.                                         |
| `WidgetLabel`       | A widget's small caption text — uppercase and mono are props, not new classes.                                                                                                                                                                                                                                                                                                     |
| `WidgetPanel`       | **The root element of every widget.** Never a bare `<div>`; it carries direction, gap, fit and edge inset. Watch `minWidth`: it **defaults to 200**, applied as `calc(200px * var(--wfs))`, so a narrower widget is silently pinned — pass `minWidth={0}`.                                                                                                                         |
| `WidgetValue`       | The primary number of a block, with its unit and an optional data-driven color.                                                                                                                                                                                                                                                                                                    |

---

## `src/shared/hooks/` — DOM and browser hooks used by two or more widgets

Hooks are for the DOM and the browser only. Everything else belongs in a store
([`rules/stores.md` → Layer rules](rules/stores.md#layer-rules)).

| Hook                    | Reach for it when                                                                                                                                                                                                                                                                         |
| ----------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `useBlink`              | Something has to flash or pulse — a hazard, a shift light, a clock running out. Writes the step to `data-blink-step` on a timer; style each step in SCSS. Never an `infinite` CSS animation (ADR-0009). `useBlinkHandle` is the variant for a blink decided inside `useReactiveDomWrite`. |
| `useCanvasAutoResize`   | A canvas has to follow its container and stay sharp — `ResizeObserver` plus the DPR transform.                                                                                                                                                                                            |
| `useClickOutside`       | An in-place control has to close when the pointer lands elsewhere.                                                                                                                                                                                                                        |
| `usePitState`           | (in `src/features/pit-service/`: it reads the pit-service store.) You need the pit and limiter state a widget draws, derived once rather than per widget.                                                                                                                                 |
| `usePointerReorder`     | A list is reordered by dragging an item by its grip, along `x` or `y` — pointer events, since the window takes the HTML drag API for dropped files. Marks the drop place; `movedBefore` applies the move.                                                                                 |
| `useReactiveCanvasLoop` | A canvas widget draws from observables: the reactive draw loop that schedules a frame when what it reads changes.                                                                                                                                                                         |
| `useReactiveDomWrite`   | **The 60 Hz escape hatch** — write a hot value straight to a DOM node or CSS variable without waking React. Read [rendering.md](rendering.md) first.                                                                                                                                      |
| `useRowMoveAnimation`   | Rows change order and should slide rather than jump (FLIP; pairs with `MOVE_DURATION_MS`).                                                                                                                                                                                                |
| `useVisibleRowCount`    | A list has to fit however tall the driver stretched the widget.                                                                                                                                                                                                                           |
| `useWidgetSettings`     | (in `src/entities/layout/`: it reads the live widgets.) **Every widget reads its own settings with this** — it takes the copy from `WidgetIdContext`. `useWidgetInstanceId` is the canvas-side variant, for draw loops a hook cannot enter.                                               |

---

## Design tokens

Never hardcode a hex, an `rem`, a `vw`/`vh`, or a raw pixel size that should
scale. `WidgetContainer` sets `--wfs = currentWidth / designWidth`, and the
functions below are what spend it. All of them are auto-injected — do **not**
import `_variables.scss`, `_functions.scss` or `_widget-tokens.scss` yourself.

| Function        | For                                                                          | Steps                                                                                 |
| --------------- | ---------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| `fs($step)`     | font size                                                                    | `xxxs` 10, `xxs` 11, `xs` 12, `sm` 13, `md` 15, `lg` 18, `xl` 22, `xxl` 28, `xxxl` 32 |
| `sp($step)`     | spacing, on a 2px grid                                                       | `xxxs` 2, `xxs` 4, `xs` 6, `sm` 8, `md` 10, `lg` 12, `xl` 16, `xxl` 20                |
| `radius($step)` | corner radius                                                                | `sm` 3, `md` 4, `lg` 6                                                                |
| `ws($px)`       | raw geometry not on a scale — grid columns, canvas and SVG sizes, icon sizes | any px                                                                                |
| `wfs($px)`      | a font size off the type scale; follows `--font-scale` like `fs()`           | any px                                                                                |
| `plate($color)` | a widget's own plate, faded by the user's background opacity                 | a colour token                                                                        |

Reach for `fs()` / `sp()` / `radius()` first; `ws()` only for geometry none of
them covers, `wfs()` only for a font size the type scale lacks — a font through
plain `ws()` ignores the user's font scale. `plate()` is for a background the
widget paints itself; text and graphics never go through it. **Never** `ws()` for a border — borders stay plain `px`, or they
vanish at small scales.

Colors come from `_widget-tokens.scss` as semantic names — `$widget-text-primary`,
`$widget-text-secondary` and the `$race-*` palette (Tailwind 500/600). A CSS
variable's name must say what it is for, never what color it is. Canvas colors,
which cannot read SCSS, repeat the same palette hexes in JS: the widget
manifests, `widgets/g-meter/g-meter-utils.ts`, `shared/lib/weather-utils.ts` and
`shared/lib/colors.ts`.

Which token where — what each chip tone means, and what is quiet, bright or
vivid — is [design/widget-design-guide.md](design/widget-design-guide.md), with
the palette drawn in [design/colors.html](design/colors.html).

Fonts: `$font-widget` (`Inter`) for everything, `$font-mono` (`JetBrains Mono`) for
figures that must not jitter between frames.

## `src/storybook/` — story helpers

How to use them: [widget-stories.md](widget-stories.md).

| helper                                   | file                                                       |
| ---------------------------------------- | ---------------------------------------------------------- |
| `defineWidgetStories`, `previewScenario` | `define-widget-stories.tsx` — the whole meta but its title |
| settings → Controls (automatic)          | `widget-settings-args.ts`                                  |
| `whenSet`                                | `story-overrides.ts` — a knob that overrides only when set |
| `withReplay`                             | `with-replay.tsx` — a burst of frames for history widgets  |
| mock builders                            | `src/features/preview/mocks/*.ts`                          |
