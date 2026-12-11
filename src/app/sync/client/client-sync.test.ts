import { describe, expect, it, vi, beforeEach } from 'vitest';

import { RemoteRoot } from '@app/roots/remote-root';
import { OverlayRoot } from '@app/roots/overlay-root';
import { MainRoot } from '@app/roots/main-root';
import { clientSnapshotFor } from './client-snapshot';
import { applyClientSnapshot } from './client-sync';
import { RemoteScreenStore } from '@features/remote-screens/remote-screen.store';
import type { RendererCore } from '@app/roots/renderer-core';
import type { WidgetInstanceContext } from '@entities/widget/widget-instances.store';
import type { RemoteControlKind } from '@shared/contracts/generated/bindings';
import type { ControlMessage } from '@shared/contracts/client-protocol';
import type { RemoteMessage } from '@shared/contracts/remote';

// Each transport's inbound handler, captured as it subscribes: the overlay's
// Tauri listener for the control event, and the remote page's socket.
const inbound = vi.hoisted(() => ({
  overlay: null as null | ((message: ControlMessage) => void),
  remote: null as null | ((message: RemoteMessage) => void),
}));

vi.mock('@shared/api/events.service', () => ({
  listenTo: vi.fn(
    async (
      event: string,
      handler: (event: { payload: ControlMessage }) => void
    ) => {
      if (event === 'client://control') {
        inbound.overlay = (message) => handler({ payload: message });
      }

      return () => {};
    }
  ),
}));

vi.mock('@shared/api/hotkeys.service', () => ({
  getOverlayModes: vi.fn(async () => ({
    dragMode: false,
    interactMode: false,
  })),
}));

vi.mock('@shared/api/remote-socket.service', () => ({
  openRemoteSocket: vi.fn(
    (options: { onMessage: (message: RemoteMessage) => void }) => {
      inbound.remote = options.onMessage;

      return () => {};
    }
  ),
}));

vi.mock('@shared/api/settings.service', () => ({
  setTelemetrySettingsSilent: vi.fn(),
  setActiveEventsSilent: vi.fn(),
}));

const { setupOverlayListeners } = await import('../listeners');
const { initRemoteSync } = await import('../remote/remote-sync');

/** A mounted standings table and chat window under the hotkeys. */
const mountHotkeyTargets = (core: RendererCore) => {
  const standings = {
    stepClass: vi.fn(),
    scrollByRows: vi.fn(),
    dispose: vi.fn(),
  };
  const chat = { scrollByRows: vi.fn(), dispose: vi.fn() };

  core.widgetInstances.open(
    { core, instanceId: 'standings', type: 'standings' },
    () => standings
  );
  core.widgetInstances.open(
    {
      core,
      instanceId: 'stream-chat',
      type: 'stream-chat',
    } as WidgetInstanceContext,
    () => chat
  );

  return { standings, chat };
};

type Targets = ReturnType<typeof mountHotkeyTargets>;

/**
 * One case per kind — a `Record` over the generated union, so a kind added in
 * Rust without a case here does not compile, exactly as the handler itself.
 */
const CASES: Record<
  RemoteControlKind,
  {
    data: unknown;
    prepare?: (core: RendererCore) => void;
    expect: (core: RendererCore, targets: Targets) => void;
  }
> = {
  'standings-class-step': {
    data: 1,
    expect: (_core, { standings }) =>
      expect(standings.stepClass).toHaveBeenCalledWith(1),
  },
  'standings-scroll': {
    data: -3,
    expect: (_core, { standings }) =>
      expect(standings.scrollByRows).toHaveBeenCalledWith(-3),
  },
  'stream-chat-scroll': {
    data: 2,
    expect: (_core, { chat }) =>
      expect(chat.scrollByRows).toHaveBeenCalledWith(2),
  },
  'track-rotation': {
    data: { trackId: 'spa', rotation: 90 },
    expect: (core) => expect(core.trackMapWidget.trackRotation).toBe(90),
  },
  'pit-service-toggle': {
    data: null,
    expect: (core) => expect(core.pitServiceWidget.panel.manualShow).toBe(true),
  },
  'stream-chat-cleared': {
    data: null,
    prepare: (core) =>
      core.chat.appendMessage({
        id: 'one',
      } as Parameters<RendererCore['chat']['appendMessage']>[0]),
    expect: (core) => expect(core.chat.messages).toEqual([]),
  },
  'layout-activated': {
    data: 'Race',
    expect: (core) => expect(core.layoutToast.message).toBe('Race'),
  },
  'page-navigation-unavailable': {
    data: null,
    expect: (core) =>
      expect(core.layoutToast.isPageNavigationUnavailable).toBe(true),
  },
  'track-map-cleared': {
    data: null,
    prepare: (core) => core.trackMapWidget.applyTrackRotation('spa', 90),
    expect: (core) => expect(core.trackMapWidget.trackRotation).toBe(0),
  },
};

const KINDS = Object.keys(CASES) as RemoteControlKind[];

beforeEach(() => {
  vi.useFakeTimers();
  inbound.overlay = null;
  inbound.remote = null;
});

describe('a signal reaching an overlay', () => {
  it('shows the paging target and its current page for three seconds per change', () => {
    const root = new OverlayRoot({ skipInit: true });
    const main = new MainRoot({ skipInit: true });
    const monitor = {
      name: 'DISPLAY1',
      bounds: { x: 0, y: 0, width: 1920, height: 1080 },
      pages: [
        { id: 'first', name: 'Relative' },
        { id: 'second', name: 'Standings' },
      ],
    };
    const layout = {
      id: 'race',
      name: 'Race',
      createdAt: 0,
      monitors: [monitor],
      widgets: [],
    };
    const snapshot = clientSnapshotFor(main, layout, monitor);
    applyClientSnapshot(root, snapshot);
    expect(root.layoutToast.pageId).toBeNull();

    const selected = { ...snapshot, pagingSelected: true };
    applyClientSnapshot(root, selected);
    expect(root.layoutToast.pageId).toBe('first');
    vi.advanceTimersByTime(2999);
    applyClientSnapshot(root, selected);
    expect(root.layoutToast.pageId).toBe('first');
    vi.advanceTimersByTime(1);
    expect(root.layoutToast.pageId).toBeNull();

    applyClientSnapshot(root, { ...selected, activePageId: 'second' });
    expect(root.layoutToast.pageId).toBe('second');
    applyClientSnapshot(root, {
      ...snapshot,
      activePageId: 'second',
    });
    expect(root.layoutToast.pageId).toBeNull();
  });

  it.each(KINDS)('%s', async (kind) => {
    const root = new OverlayRoot({ skipInit: true });
    const targets = mountHotkeyTargets(root);

    await setupOverlayListeners(root);
    CASES[kind].prepare?.(root);
    inbound.overlay!({ type: kind, data: CASES[kind].data });

    CASES[kind].expect(root, targets);
  });
});

describe('the same signal reaching a remote screen', () => {
  it('clears the old map and restores the received angle for a new track', async () => {
    const root = new RemoteRoot();
    initRemoteSync(root, new RemoteScreenStore('stream'), '');
    inbound.remote!({
      type: 'track-shape',
      data: { trackId: 1, svgPath: '', viewBox: '0 0 1 1', points: [] },
    });
    inbound.remote!({
      type: 'track-rotation',
      data: { trackId: '2', rotation: 90 },
    });

    await root.trackMapWidget.onTrackChanged('2');

    expect(root.trackMapWidget.trackShape).toBeNull();
    expect(root.trackMapWidget.trackRotation).toBe(90);
  });

  it.each(KINDS)('%s', (kind) => {
    const root = new RemoteRoot();
    const targets = mountHotkeyTargets(root);

    initRemoteSync(root, new RemoteScreenStore('stream'), '');
    CASES[kind].prepare?.(root);
    inbound.remote!({ type: kind, data: CASES[kind].data });

    CASES[kind].expect(root, targets);
  });
});
