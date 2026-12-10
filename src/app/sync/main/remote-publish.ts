import { reaction, runInAction, compareStructural } from 'mobx';

import { listenRemoteDevice, listenTo } from '@shared/api/events.service';
import {
  publishRemoteSnapshot,
  startRemoteServer,
  stopRemoteServer,
} from '@shared/api/remote.service';
import { resolveAppLanguage } from '@entities/app-settings/app-settings.store';
import {
  clientSnapshotFor,
  snapshotAppInputs,
} from '../client/client-snapshot';
import type { MainRoot } from '@app/roots/main-root';
import type { ClientSnapshot } from '@shared/contracts/client-protocol';
import type { RemoteDevice } from '@shared/contracts/generated/bindings';

/**
 * Main-window half of the remote screens: it owns the server's lifetime and
 * feeds it one snapshot per remote screen.
 *
 * The server reports viewport changes and page navigation for the browser's
 * own screen. Page navigation changes the runtime view in main.
 */

/** Enough to coalesce a drag in the layout editor into one publish. */
const PUBLISH_DEBOUNCE_MS = 150;

/**
 * A remote screen's snapshot: the client snapshot (ADR-0007) of its screen, in
 * the layout that holds it — which need not be the live one.
 */
const snapshotFor = (root: MainRoot, slug: string): ClientSnapshot | null => {
  const target = root.layouts.remoteScreenBySlug(slug);

  return target ? clientSnapshotFor(root, target.layout, target.screen) : null;
};

const publishAll = (root: MainRoot) => {
  for (const group of root.layouts.groupedRemoteScreens) {
    const snapshot = snapshotFor(root, group.slug);

    if (!snapshot) continue;

    void publishRemoteSnapshot(group.slug, snapshot).catch((error: unknown) =>
      console.error('[remote-publish] failed to publish snapshot:', error)
    );
  }
};

/**
 * Matches a screen to the device that just opened it — once.
 *
 * The size chosen when creating a screen is a guess from a preset list, so the
 * first device to report in gets to correct it unless the screen was already
 * resized. Every report after that is only offered in settings: a second
 * device with a different screen, or an address
 * bar sliding in and out, must not silently reshape a layout that has already
 * been built. Resizing the browser window needs no help either — the page
 * scales the whole layout to whatever viewport it has.
 */
const fitScreenOnFirstConnect = (root: MainRoot, device: RemoteDevice) => {
  // A backgrounded tab can report a real width with a zero height; fitting to
  // that would flatten the screen, and the one-shot flag means nothing repairs
  // it later.
  if (
    !device.connected ||
    device.viewportWidth <= 0 ||
    device.viewportHeight <= 0
  ) {
    return;
  }

  const target = root.layouts.remoteScreenBySlug(device.slug);

  if (!target || target.screen.fittedToDevice) return;

  root.layouts.resizeRemoteScreenBySlug(
    device.slug,
    device.viewportWidth,
    device.viewportHeight
  );
};

export const registerRemotePublishing = (root: MainRoot) => {
  const applyServerState = async () => {
    const settings = root.appSettings.appSettings;

    if (!settings.remoteEnabled) {
      runInAction(() => root.remoteDevices.setServerError(''));

      await stopRemoteServer().catch((error: unknown) =>
        console.error('[remote-publish] failed to stop server:', error)
      );

      // A stopped server has no clients, and the devices it knew about are not
      // connected to anything any more.
      runInAction(() => root.remoteDevices.reset());

      return;
    }

    try {
      await startRemoteServer({
        port: settings.remotePort,
        lan: true,
        token: settings.remoteToken,
        telemetryHz: settings.remoteTelemetryHz,
        // Resolved here rather than in the backend: 'system' means the user's
        // OS locale, and the frontend is what knows how that resolved.
        language: resolveAppLanguage(settings.language),
      });

      runInAction(() => root.remoteDevices.setServerError(''));

      // The server starts with an empty cache, so a device that reconnects
      // before the next layout edit still gets its screen.
      publishAll(root);
    } catch (error) {
      // Shown in settings, not only logged: the usual cause is a port another
      // program holds, and there is nothing about "not running" that tells the
      // user to go and change the port.
      runInAction(() =>
        root.remoteDevices.setServerError(
          error instanceof Error ? error.message : String(error)
        )
      );
    }
  };

  const deviceUnlisten = listenRemoteDevice((device) => {
    runInAction(() => root.remoteDevices.upsert(device));
    fitScreenOnFirstConnect(root, device);
  });
  const pageUnlisten = listenTo<{ slug: string; direction: 1 | -1 }>(
    'remote://page-step',
    ({ payload }) => {
      const target = root.layouts.remoteScreenBySlug(payload.slug);

      if (target && (payload.direction === 1 || payload.direction === -1)) {
        root.layouts.cycleScreenPage(
          target.layout,
          target.screen,
          payload.direction
        );
      }
    }
  );

  const disposers = [
    reaction(
      () => {
        const settings = root.appSettings.appSettings;

        return [
          settings.remoteEnabled,
          settings.remotePort,
          settings.remoteToken,
          settings.remoteTelemetryHz,
          settings.language,
          root.remoteDevices.restartToken,
        ] as const;
      },
      () => void applyServerState(),
      { fireImmediately: true, equals: (a, b) => a.every((v, i) => v === b[i]) }
    ),

    // `changeToken` moves on every widget settings change, and the active
    // layout id on every switch — a remote screen follows the session the same
    // way a monitor does.
    reaction(
      () => [root.settingsMutations.changeToken, ...snapshotAppInputs(root)],
      () => {
        if (!root.appSettings.appSettings.remoteEnabled) return;

        publishAll(root);
      },
      { delay: PUBLISH_DEBOUNCE_MS, equals: compareStructural }
    ),
  ];

  return () => {
    void deviceUnlisten.then((unlisten) => unlisten());
    void pageUnlisten.then((unlisten) => unlisten());
    disposers.forEach((dispose) => dispose());
  };
};
