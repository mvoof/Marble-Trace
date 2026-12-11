import {
  fuelStrategyOf,
  pitStrategyOf,
} from '@entities/app-settings/app-settings.store';
import {
  playerCarClass,
  ruleLayoutFor,
} from '@entities/layout/auto-switch-rules';
import { widgetsOnMonitor } from '@entities/layout/virtual-desktop';
import { cloneMonitor } from '@shared/lib/remote-screen';
import type { MainRoot } from '@app/roots/main-root';
import type {
  ClientSnapshot,
  OverlaySnapshot,
} from '@shared/contracts/client-protocol';
import type {
  LayoutMonitor,
  SavedLayout,
} from '@shared/contracts/widget-settings';

/** The layout auto-switch puts on in the garage in this car, or `null`. */
const garageLayoutId = (root: MainRoot): string | null =>
  ruleLayoutFor(root.layouts.autoSwitchRules, {
    context: 'Garage',
    carClass: playerCarClass(root.carCatalogue.cars, root.session.playerCar),
    carId: root.session.playerCar?.carId ?? null,
  });

/**
 * What one client draws, as main holds it: one screen of one layout, the
 * widgets standing on it, and the app-level values those widgets read. The
 * same for an overlay and a remote screen (ADR-0007) — which screen, and which
 * layout, is the caller's to say.
 */
export const clientSnapshotFor = (
  root: MainRoot,
  layout: SavedLayout,
  monitor: LayoutMonitor
): ClientSnapshot => {
  const settings = root.appSettings.appSettings;

  return {
    layoutId: layout.id,
    layoutName: layout.name,
    monitor: cloneMonitor(monitor),
    ...(monitor.pages
      ? { activePageId: root.layouts.screenPageId(layout, monitor) }
      : {}),
    ...(layout.id === root.layouts.liveLayoutId &&
    root.layouts.pagingTargetMonitor?.name === monitor.name
      ? { pagingSelected: true }
      : {}),
    widgets: widgetsOnMonitor(layout.widgets, monitor.name).filter((widget) =>
      root.layouts.isWidgetOnScreenPage(layout, widget)
    ),
    hideAllWidgets: settings.hideAllWidgets,
    hideWidgetsWhenGameClosed: settings.hideWidgetsWhenGameClosed,
    hidesOffTrack: settings.autoSwitchLayouts && garageLayoutId(root) === null,
    units: root.units.unitSystem,
    language: settings.language,
    steeringLock: settings.steeringLock,
    carLength: settings.carLength,
    pitStrategy: pitStrategyOf(settings),
    fuelStrategy: fuelStrategyOf(settings),
    interactHotkeyMode: settings.interactHotkeyMode,
    // Overrides, not the effective map: the overlay layers the same registry
    // defaults underneath.
    bindings: root.bindings.overrides,
    streamChatHideCommands: settings.streamChatHideCommands,
    streamChatIgnoredBots: settings.streamChatIgnoredBots,
    settingsLocked: root.appSettings.settingsLocked,
  };
};

/**
 * An overlay's snapshot: its monitor of the live layout. Null when the live
 * layout has no such monitor — the window is about to be closed, and there is
 * nothing for it to draw meanwhile.
 *
 * The live layout, never the edited one: an overlay draws what is on screen,
 * which the editor may be holding apart from what it works on.
 */
export const overlaySnapshotFor = (
  root: MainRoot,
  monitorName: string
): OverlaySnapshot | null => {
  const layout = root.layouts.liveLayout;
  const monitor = layout?.monitors.find((entry) => entry.name === monitorName);

  if (!layout || !monitor) {
    return null;
  }

  return {
    ...clientSnapshotFor(root, layout, monitor),
    ...overlaySnapshotInputs(root),
  };
};

export const overlaySnapshotInputs = (
  root: MainRoot
): Omit<OverlaySnapshot, keyof ClientSnapshot> => {
  const { editorShowGrid, editorSnapToGrid, editorGridSize } =
    root.appSettings.appSettings;

  return {
    layoutChoices: root.layouts.layouts.map(({ id: layoutId, name }) => ({
      id: layoutId,
      name,
    })),
    editorShowGrid,
    editorSnapToGrid,
    editorGridSize,
  };
};

/**
 * Everything a snapshot reads that no settings token moves, for the reactions
 * that republish: a change to any of these, or to `changeToken`, is a new
 * snapshot for every client.
 */
export const snapshotAppInputs = (root: MainRoot): unknown[] => {
  const settings = root.appSettings.appSettings;

  return [
    root.layouts.liveLayoutId,
    root.layouts.screenPageRevision,
    settings.hideAllWidgets,
    settings.hideWidgetsWhenGameClosed,
    settings.autoSwitchLayouts,
    garageLayoutId(root),
    root.units.unitSystem,
    settings.language,
    settings.steeringLock,
    settings.carLength,
    pitStrategyOf(settings),
    fuelStrategyOf(settings),
    settings.interactHotkeyMode,
    root.bindings.mutationId,
    settings.streamChatHideCommands,
    settings.streamChatIgnoredBots,
  ];
};
