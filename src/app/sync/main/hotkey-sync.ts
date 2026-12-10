import { reaction, type IReactionDisposer, compareStructural } from 'mobx';

import { listenTo, type UnlistenFn } from '@shared/api/events.service';
import {
  setHotkeyBindings,
  setHotkeyContext,
} from '@shared/api/hotkeys.service';
import { applySettingsAction } from '@features/hotkey-bindings/settings-actions';
import {
  SCREEN_PAGE_ACTION_PREFIX,
  screenPageHotkeyActions,
} from '@features/hotkey-bindings/screen-page-actions';
import { screenPages } from '@shared/lib/screen-pages';
import type { MainRoot } from '@app/roots/main-root';
import type { HotkeySettingsAction } from '@shared/contracts/generated/bindings';
import { HOTKEY_SETTINGS_ACTION_EVENT } from '@shared/api/sim-events';

const reportFailure = (what: string) => (error: unknown) =>
  console.error(`[bindings] ${what} failed`, error);

/**
 * The main window's half of the hotkeys. The dispatcher runs in the backend
 * (`mt-hotkeys`); main tells it what is bound and what the layout
 * gate reads, and applies the settings actions it hands back — the settings
 * are main's to write.
 *
 * Registered after hydration, so the first map pushed is the user's: until it
 * arrives the backend has nothing registered, rather than the shipped defaults
 * over keys the user may have cleared.
 */
export const registerHotkeyReactions = (
  root: MainRoot
): IReactionDisposer[] => [
  reaction(
    () => screenPageHotkeyActions(root.layouts.layouts),
    (actions) => root.bindings.setScreenPageActions(actions),
    { equals: compareStructural, fireImmediately: true }
  ),
  // The effective map, not the overrides: the backend has no registry of
  // defaults to layer them over.
  reaction(
    () => root.bindings.mutationId,
    () => {
      setHotkeyBindings(root.bindings.bindings).catch(
        reportFailure('pushing the bindings')
      );
    },
    { fireImmediately: true }
  ),
  reaction(
    () => ({
      widgetsOnScreen: root.liveWidgets.onScreenWidgetTypes,
      interactHotkeyMode: root.appSettings.appSettings.interactHotkeyMode,
      interactAutoOffSeconds:
        root.appSettings.appSettings.interactAutoOffSeconds,
    }),
    (context) => {
      setHotkeyContext(context).catch(reportFailure('pushing the context'));
    },
    { equals: compareStructural, fireImmediately: true }
  ),
];

const applyScreenPageAction = (root: MainRoot, actionId: string) => {
  const [operation, layoutId, monitorName, pageId, edge] = actionId
    .slice(SCREEN_PAGE_ACTION_PREFIX.length)
    .split(':')
    .map(decodeURIComponent);
  const { layouts } = root;
  if (operation === 'hold' && edge === 'release') {
    const heldLayout = layouts.byId(layoutId);
    const heldMonitor = heldLayout?.monitors.find(
      (screen) => screen.name === monitorName
    );

    if (heldLayout && heldMonitor) {
      layouts.holdScreenPage(heldLayout, heldMonitor, pageId, false);
    }

    return;
  }

  const layout = layouts.liveLayout;

  if (!layout || (layoutId && layoutId !== layout.id)) {
    return;
  }

  if (operation === 'next-screen' || operation === 'previous-screen') {
    layouts.cyclePagingScreen(operation === 'next-screen' ? 1 : -1);

    return;
  }

  const monitor =
    layout.monitors.find(
      (screen) => screen.name === (monitorName || layouts.selectedPagingScreen)
    ) ??
    (monitorName
      ? undefined
      : layout.monitors.find((screen) => screenPages(screen).length > 1));

  if (!monitor) {
    return;
  }

  if (operation === 'next' || operation === 'previous') {
    layouts.cycleScreenPage(layout, monitor, operation === 'next' ? 1 : -1);
  } else if (operation === 'show') {
    layouts.selectScreenPage(layout, monitor, pageId);
  } else if (operation === 'hold') {
    layouts.holdScreenPage(layout, monitor, pageId, true);
  }
};

export const listenSettingsActions = (root: MainRoot): Promise<UnlistenFn> =>
  listenTo<HotkeySettingsAction>(HOTKEY_SETTINGS_ACTION_EVENT, (event) => {
    try {
      const { actionId } = event.payload;

      if (actionId.startsWith(SCREEN_PAGE_ACTION_PREFIX)) {
        applyScreenPageAction(root, actionId);
      } else {
        applySettingsAction(root, actionId);
      }
    } catch (error) {
      console.error(
        `[bindings] action "${event.payload.actionId}" failed`,
        error
      );
    }
  });
