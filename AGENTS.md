# AGENTS.md

Marble Trace: an iRacing overlay. Tauri 2 + Rust backend (`kerb` for the sim),
React 19 + MobX + SCSS Modules frontend, Ant Design in the main window. Two
kinds of window: `main` (settings) and one transparent `overlay-<monitor>` per
monitor; browsers on the LAN render remote screens.

## Commands

```bash
npm run tauri:dev          # start app in dev mode (also regenerates bindings.ts)
npm run tauri:build:dev    # dev build (no signing)
npm run tauri:build:release

npm test                   # vitest run (also runs on commit via lefthook)
npm run typecheck          # tsc --noEmit, app and vite config
npm run lint               # oxlint --type-aware
npm run lint:fix
npm run format             # oxfmt write
npm run storybook          # isolated widget stories on :6006

cd src-tauri && cargo fmt
cd src-tauri && cargo clippy --all-targets   # --all-targets or test modules go unlinted
RUST_LOG=marble_trace_lib=debug,mt_telemetry=debug npm run tauri:dev   # verbose logs: app + named crates
MARBLE_TRACE_RECORD=<dir> npm run tauri:dev         # record live sessions as tapes (dev feature)
MARBLE_TRACE_REPLAY=<tape> npm run tauri:dev        # play a tape instead of the sim (dev feature)
npm run perf:build                                     # the release binary perf and perf:game measure
npm run perf:game -- run --name <n> --layout <layout>  # PresentMon capture of what the overlay costs the game
UPDATE_BINDINGS=1 cargo test --features dev regenerates_the_contract  # regenerate contracts without the app
```

Environment variables: `CONTRIBUTING.md` → Environment variables.

## Workflow

- **Tauri → GPUI migration.** Apply these steps to every ticket and pass them
  to the next session. Read the original React components, SCSS, tokens, assets
  and interaction states before implementing UI. Trace behavior through MobX
  stores, services, Rust commands and tests. Port domain rules and data operations
  to Rust modules testable without GPUI. Keep rendering, local interaction state
  and command dispatch in the UI.
  Preserve Tauri behavior and design from the first implementation. Only small
  visual changes that improve the design are acceptable, subject to explicit
  owner decisions. Before accepting UI, compare the real Tauri and GPUI windows
  at the same size, DPI, language and data in each affected state. Fix discrepancies
  in the same ticket. Record the comparison and justify any retained differences
  in the Answer. If parity is infeasible, stop and consult the owner (Q358–359).
- **Use the relevant engineering skill** from
  [mattpocock/skills](https://github.com/mattpocock/skills) for agent work.
  Follow the repository guidance in
  [`docs/agents/mattpocock-skills.md`](docs/agents/mattpocock-skills.md).
- **Check project skills** in `.agents/skills/` for task-specific workflows.
  Read the matching `SKILL.md` and its linked references before acting on that
  workflow.
- Object when a proposed solution seems wrong: give arguments, wait for confirmation.
- Work on a branch. Commit when the work is done and the hooks pass, Conventional
  Commits style. **Pushing is the user's call, every time** — a new branch too.
- Use Conventional Commits for pull request titles, with an optional scope.
  For example, `fix: keep incident outlines visible and match their length to the fill`.
- **Changelog, once per branch, right before the pull request** — not on every
  commit. `CHANGELOG.md` → `## [Unreleased]`, under Added / Changed / Removed /
  Fixed, in the user's words. Use one short bullet per user-visible change.
  Keep the controls and editor changes that belong to a feature in that feature's
  Added bullet. Describe the final behavior of unreleased features. In Fixed,
  name the shipped symptom and what now works in one sentence, even for bugs
  found on an unrelated branch. Include technical details only when they change
  what the user sees or does. A release renames `[Unreleased]` to
  `## [x.y.z] — YYYY-MM-DD` and opens a new empty `[Unreleased]` above it.
- Read external library docs through `context7`.
- Check UI in the real app: follow
  [`docs/agents/mcp-setup.md`](docs/agents/mcp-setup.md) to configure Tauri MCP,
  run `tauri:dev`, start `driver_session` on port 9223, and use the webview
  tools. Storybook for isolated widgets. Never a plain browser.
- Issues and specs: `.scratch/<feature>/` (`docs/agents/issue-tracker.md`).
  Terms: `CONTEXT.md`; decisions: `docs/adr/`.

## Read before you touch

The rules live in `docs/rules/`; each section opens with what holds it (lint,
compiler, test, or review). Read the file for the area before editing it.

| touching                                                                     | read                                                                 |
| ---------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| imports between layers or slices, a new file's place                         | `docs/rules/layers.md`, `docs/rules/widgets.md` → Where a file lives |
| `src-tauri/`: crates, contract, car badges, hotkeys, packaging               | `docs/rules/backend.md`                                              |
| the bundle: rates, gated fields, rounding, slow slice, inspector, pit orders | `docs/rules/telemetry.md`                                            |
| stores, window roots, main↔overlay/remote sync, layout editor, settings file | `docs/rules/stores.md`, `docs/settings-schema.md`                    |
| any widget: system, instances, appearance, panel, story, checklist           | `docs/rules/widgets.md`; building one: `docs/widget-authoring.md`    |
| a component reading telemetry or a computed frame; blinking, transitions     | `docs/rendering.md`, `docs/adr/0009-…` — before writing it           |
| code style, SCSS, tokens, `ws()`, live numbers                               | `docs/rules/frontend-style.md`, `docs/widget-toolbox.md`             |
| a widget's colors, chip looks, text styles                                   | `docs/design/widget-design-guide.md`                                 |
| why something is built this way                                              | `docs/architecture.md`, `docs/adr/`                                  |

## Rules that apply everywhere

- **Reuse first.** Check existing project code and maintained libraries for
  compatibility with the target platforms and pinned dependencies. Prefer a
  compatible solution. Write a small implementation only when no suitable
  option exists or the lightest compatible option adds disproportionate build,
  download, or runtime cost. Explain the trade-off with concrete evidence.
  For security-sensitive code (cryptography, authentication, secret storage),
  always use vetted libraries or platform APIs. If none fit, stop and discuss
  the constraint with the owner.

- **Layers, one way.** Backend: a Cargo workspace, one crate per layer or
  domain under `src-tauri/crates/`; kerb lives in `mt-sim-*` alone, tauri in
  the app alone (`docs/rules/backend.md` has the graph). Frontend
  `app → pages → widgets → features → entities → shared`; a slice never imports
  a sibling slice (named exceptions: `allowedSiblings` in `.oxlintrc.json`).
  Direct file paths; no `index.ts`, no barrels.
- **Generated contracts are untouched.** Everything in
  `src/shared/contracts/generated/` (specta's `bindings.ts` and the
  `ts_values!` outputs) is regenerated, never edited, never formatted by
  hand — the commit hook formats them.
- **Stores through context hooks**, never as singletons. Business logic in MobX
  stores; components only read stores, never `@tauri-apps/*` or `@shared/api/*`.
- **Main owns the settings.** Overlays change a setting only by command; remote
  screens are read-only (ADR-0007).
- **Every component is `observer()`.** Hot fields (`carDynamics`, `carInputs`,
  `carPositions`, `lapDelta`, `driverEntries`, `relative`, `proximity`,
  `fieldEntries`, `relativeEntries`, `relativePlayerEntry`) are read only inside
  `useReactiveDomWrite` / `useReactiveCanvasLoop` — lint holds it
  (`layers/reactive-hot-fields`); writes go through `shared/ui/live`
  (`docs/rendering.md`).
- **One overlay clock.** Publish only on it; nothing animates between bundles —
  state-change transitions only, blinking through `useBlink` (ADR-0009).
- **Gated telemetry is declared** in the widget's `manifest.ts`
  (`telemetryEvents`) for every gated field it reads.
- **A widget is its slice**: `settings-schema.ts`, `manifest.ts` (plain data,
  never imports its component), `mount.ts`, `*SettingsPanel.tsx` — all collected
  by glob, no shared list to edit. Read `widget.type`, never `widget.id`.
- **Settings format changes**: confirm with the user first; one schema version
  per release (`git tag --contains`); migrations are pure, with frozen literals.
- **Code style**: named arrow functions, descriptive names (no 1–3 char names),
  named constants, block `if/else` with blank lines around and before `return`,
  comments only where the code cannot speak. `lucide-react` icons, semantic
  colour tokens, `fs()`/`sp()`/`radius()` sizing, `FixedDigits` for live numbers.
- **Payloads are finite**: `Option`, never `f32::INFINITY`/`NAN`.
