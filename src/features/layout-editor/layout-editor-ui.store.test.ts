import { beforeEach, describe, expect, it, vi } from 'vitest';
import { makeAutoObservable, runInAction } from 'mobx';

import {
  deleteBackgroundImage,
  saveBackgroundImage,
} from '@entities/layout/layout-background';

import {
  LayoutEditorUiStore,
  type LayoutEditorUiLayouts,
} from './layout-editor-ui.store';

vi.mock('@entities/layout/layout-background', () => ({
  saveBackgroundImage: vi.fn(),
  deleteBackgroundImage: vi.fn(),
}));

const SCREEN = { x: 0, y: 0, width: 1920, height: 1080 };

const makeLayouts = () =>
  makeAutoObservable({
    editingLayoutId: 'race' as string | null,
    editingLayout: {
      monitors: [
        { name: 'LEFT', bounds: SCREEN },
        { name: 'RIGHT', bounds: { ...SCREEN, x: 1920 } },
      ],
      backgroundImages: { LEFT: 'old-left.png' } as Record<string, string>,
    },
    setMonitorBackground(monitorName: string, image: string | undefined) {
      if (image) {
        this.editingLayout.backgroundImages[monitorName] = image;
      } else {
        delete this.editingLayout.backgroundImages[monitorName];
      }
    },
  });

const makeStore = () => {
  const layouts = makeLayouts();
  const store = new LayoutEditorUiStore(
    layouts as unknown as LayoutEditorUiLayouts,
    'baseline',
    {
      getWidget: (id) => {
        if (id === 'weather') {
          return { monitor: 'RIGHT' };
        }

        return undefined;
      },
    }
  );

  return { layouts, store };
};

describe('LayoutEditorUiStore', () => {
  it('uses the selected widget’s screen when opening or updating screen settings', () => {
    const { store } = makeStore();
    store.focusMonitor('LEFT');
    store.showScreenSettings('LEFT');
    store.selectWidget('weather');

    expect(store.screenSettingsMonitorName).toBe('RIGHT');

    store.showScreenSettings(null);
    expect(store.defaultScreenSettingsMonitorName).toBe('RIGHT');
    store.dispose();
  });

  it('switches the inspector without losing the selected widget or screen', () => {
    const { store } = makeStore();
    store.selectWidget('fuel');
    expect(store.defaultScreenSettingsMonitorName).toBe('LEFT');

    store.showScreenSettings('RIGHT');
    expect(store.isInspectorOpen).toBe(true);
    expect(store.screenSettingsMonitorName).toBe('RIGHT');
    store.showScreenSettings(null);
    expect(store.selectedWidgetId).toBe('fuel');
    expect(store.screenSettingsMonitorName).toBeNull();
    expect(store.defaultScreenSettingsMonitorName).toBe('RIGHT');

    store.focusMonitor('LEFT');
    expect(store.defaultScreenSettingsMonitorName).toBe('LEFT');
    store.dispose();
  });

  it('keeps a hidden widget in the list until forgotten or another layout opens', () => {
    const { layouts, store } = makeStore();

    store.keepInWidgetList('LEFT', 'fuel');

    expect(store.isKeptInWidgetList('LEFT', 'fuel')).toBe(true);
    expect(store.isKeptInWidgetList('RIGHT', 'fuel')).toBe(false);

    store.keepInWidgetList('LEFT', 'weather');
    store.forgetInWidgetList('LEFT', 'fuel');
    expect(store.isKeptInWidgetList('LEFT', 'fuel')).toBe(false);
    expect(store.isKeptInWidgetList('LEFT', 'weather')).toBe(true);

    store.forgetWidgetListKeeps();
    expect(store.isKeptInWidgetList('LEFT', 'weather')).toBe(false);

    store.keepInWidgetList('LEFT', 'fuel');
    runInAction(() => {
      layouts.editingLayoutId = 'practice';
    });

    expect(store.isKeptInWidgetList('LEFT', 'fuel')).toBe(false);
    store.dispose();
  });

  it('drops the selection when another layout is opened', () => {
    const { layouts, store } = makeStore();

    store.selectWidget('fuel');
    runInAction(() => {
      layouts.editingLayoutId = 'practice';
    });

    expect(store.selectedWidgetId).toBeNull();
    store.dispose();
  });

  it('reads an empty id as no selection', () => {
    const { store } = makeStore();

    store.selectWidget('');

    expect(store.selectedWidgetId).toBeNull();
    store.dispose();
  });

  it('pins and unpins a widget\u2019s ratio', () => {
    const { store } = makeStore();

    store.selectWidget('fuel');
    store.toggleRatioLock('fuel');
    expect(store.isSelectedRatioLocked).toBe(true);

    store.toggleRatioLock('fuel');
    expect(store.isSelectedRatioLocked).toBe(false);
    store.dispose();
  });

  it('closes the widget drawer when the overview comes back', () => {
    const { store } = makeStore();

    store.setFullscreen(true);
    store.setPanelOpen(true);
    store.setFullscreen(false);

    expect(store.viewMode).toBe('overview');
    expect(store.isPanelOpen).toBe(false);
    store.dispose();
  });
});

describe('LayoutEditorUiStore view modes', () => {
  it('opens on the overview of every screen', () => {
    const { store } = makeStore();

    expect(store.viewMode).toBe('overview');
    expect(store.focusedMonitorName).toBeNull();
    expect(store.isCanvasOnly).toBe(false);
    store.dispose();
  });

  it('goes full size on the screen picked in the overview', () => {
    const { store } = makeStore();

    store.focusMonitor('RIGHT');

    expect(store.viewMode).toBe('fullSize');
    expect(store.isCanvasOnly).toBe(true);
    store.dispose();
  });

  it('goes back to the overview when full size lets go of its screen', () => {
    const { store } = makeStore();

    store.focusMonitor('RIGHT');
    store.focusMonitor(null);

    expect(store.viewMode).toBe('overview');
    store.dispose();
  });

  it('goes full size on the first screen when none is in focus', () => {
    const { store } = makeStore();

    store.showFullSize();

    expect(store.viewMode).toBe('fullSize');
    expect(store.focusedMonitorName).toBe('LEFT');
    store.dispose();
  });

  it('keeps the screen in focus when going full size', () => {
    const { store } = makeStore();

    store.focusMonitor('RIGHT');
    store.showOverview();
    store.focusMonitor('RIGHT');
    store.showFullSize();

    expect(store.focusedMonitorName).toBe('RIGHT');
    store.dispose();
  });

  it('lets go of the screen in the overview', () => {
    const { store } = makeStore();

    store.focusMonitor('RIGHT');
    store.setPanelOpen(true);
    store.showOverview();

    expect(store.viewMode).toBe('overview');
    expect(store.focusedMonitorName).toBeNull();
    expect(store.isPanelOpen).toBe(false);
    store.dispose();
  });

  it('keeps the drawers between full size and fullscreen', () => {
    const { store } = makeStore();

    store.focusMonitor('RIGHT');
    store.setPanelOpen(true);
    store.setFullscreen(true);
    store.setFullscreen(false);

    expect(store.viewMode).toBe('fullSize');
    expect(store.focusedMonitorName).toBe('RIGHT');
    expect(store.isPanelOpen).toBe(true);
    store.dispose();
  });

  it('shows every screen in fullscreen when none is in focus, as before', () => {
    const { store } = makeStore();

    store.setFullscreen(true);
    store.focusMonitor('LEFT');
    store.focusMonitor(null);

    expect(store.viewMode).toBe('fullscreen');
    expect(store.isFullscreen).toBe(true);
    expect(store.focusedMonitorName).toBeNull();
    store.dispose();
  });
});

describe('LayoutEditorUiStore backgrounds', () => {
  beforeEach(() => {
    vi.mocked(saveBackgroundImage).mockReset();
    vi.mocked(deleteBackgroundImage).mockReset();
  });

  it('offers every screen but the focused one as a move target', () => {
    const { store } = makeStore();

    expect(store.unfocusedMonitorNames).toEqual(['LEFT', 'RIGHT']);

    store.focusMonitor('LEFT');
    expect(store.unfocusedMonitorNames).toEqual(['RIGHT']);
    store.dispose();
  });

  it('replaces the picture on the selected screen in the overview', async () => {
    const { layouts, store } = makeStore();

    vi.mocked(saveBackgroundImage).mockResolvedValue('new.png');
    store.setUploadingBackground(true);

    await store.setBackgroundFromFile(new File(['x'], 'shot.JPG'), {
      layoutId: 'race',
      monitorName: 'LEFT',
    });

    expect(saveBackgroundImage).toHaveBeenCalledWith(
      'race',
      expect.any(Uint8Array),
      'jpg'
    );
    expect(deleteBackgroundImage).toHaveBeenCalledWith('old-left.png');
    expect(layouts.editingLayout.backgroundImages.LEFT).toBe('new.png');
    expect(store.isUploadingBackground).toBe(false);
    store.dispose();
  });

  it('puts a picture on the selected screen while another screen is focused', async () => {
    const { layouts, store } = makeStore();

    vi.mocked(saveBackgroundImage).mockResolvedValue('right.png');
    store.focusMonitor('LEFT');

    await store.setBackgroundFromFile(new File(['x'], 'shot.png'), {
      layoutId: 'race',
      monitorName: 'RIGHT',
    });

    expect(deleteBackgroundImage).not.toHaveBeenCalled();
    expect(layouts.editingLayout.backgroundImages.RIGHT).toBe('right.png');
    store.dispose();
  });

  it('ends the upload when the picker was dismissed', async () => {
    const { store } = makeStore();

    store.setUploadingBackground(true);
    await store.setBackgroundFromFile(undefined, null);

    expect(saveBackgroundImage).not.toHaveBeenCalled();
    expect(store.isUploadingBackground).toBe(false);
    store.dispose();
  });

  it('clears the screen’s picture and its file', () => {
    const { layouts, store } = makeStore();

    store.focusMonitor('RIGHT');
    store.clearBackground('LEFT');

    expect(deleteBackgroundImage).toHaveBeenCalledWith('old-left.png');
    expect(layouts.editingLayout.backgroundImages.LEFT).toBeUndefined();
    store.dispose();
  });
});

describe('the monitor arrangement above the canvas', () => {
  it('is hidden until the user shows it', () => {
    const { store } = makeStore();

    expect(store.isArrangementShown).toBe(false);

    store.setArrangementShown(true);

    expect(store.isArrangementShown).toBe(true);
    store.dispose();
  });

  it('stays shown when another layout is opened', () => {
    const { layouts, store } = makeStore();

    store.setArrangementShown(true);
    store.showOverview();
    runInAction(() => {
      layouts.editingLayoutId = 'practice';
    });

    expect(store.isArrangementShown).toBe(true);
    store.dispose();
  });
});
