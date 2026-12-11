import { describe, it, expect, beforeEach } from 'vitest';

import { MainRoot } from '@app/roots/main-root';
import { buildSettings } from '@app/sync/main/persistence';
import { decodeLayout, encodeLayout } from '@app/sync/main/settings-file';

import { LayoutsStore } from './layouts.store';
import { deleteLayout } from '@features/layout-editor/layout-gestures';
import { layoutGestureStores } from '@features/layout-editor/layout-gestures';
import { SettingsMutationLog } from './mutation-log.store';
import type {
  AutoSwitchRule,
  LayoutMonitor,
  SavedLayout,
  SessionContext,
} from '@shared/contracts/widget-settings';

const DISPLAY: LayoutMonitor = {
  name: 'DISPLAY1',
  bounds: { x: 0, y: 0, width: 1920, height: 1080 },
};

const SECOND_DISPLAY: LayoutMonitor = {
  name: 'DISPLAY2',
  bounds: { x: 1920, y: 0, width: 1920, height: 1080 },
};

const sessionRule = (
  context: SessionContext | null,
  layoutId: string
): AutoSwitchRule => ({
  id: `${context ?? 'any'}-${layoutId}`,
  context,
  carClass: null,
  carId: null,
  layoutId,
});

const layoutNamed = (id: string, monitors: LayoutMonitor[]): SavedLayout => ({
  id,
  name: id,
  createdAt: 0,
  monitors,
  widgets: [],
});

describe('screen pages', () => {
  it('restores each remote screen page when its layout goes live again', () => {
    const store = new LayoutsStore(new SettingsMutationLog());
    const pages = ['first', 'second', 'third'].map((id) => ({ id, name: id }));
    const remote: LayoutMonitor = {
      ...DISPLAY,
      kind: 'remote',
      slug: 'tablet',
      name: 'Tablet',
      pages,
    };
    const otherScreen = { ...remote, slug: 'phone', name: 'Phone' };
    store.setLayouts(
      [
        layoutNamed('race', [remote, otherScreen]),
        layoutNamed('garage', [remote]),
      ],
      'race'
    );
    const race = store.liveLayout!;
    const [tablet, phone] = race.monitors;

    expect(store.screenPageId(race, tablet)).toBe('first');
    store.cycleScreenPage(race, tablet, 1);
    store.cycleScreenPage(race, tablet, 1);
    store.holdScreenPage(race, tablet, 'first', true);
    expect(store.screenPageId(race, tablet)).toBe('first');

    store.setPinnedLiveLayoutId('garage');
    store.clearHeldScreenPages();
    const garage = store.liveLayout!;
    expect(store.screenPageId(garage, garage.monitors[0])).toBe('first');

    store.setPinnedLiveLayoutId('race');
    store.clearHeldScreenPages();
    expect(store.screenPageId(race, tablet)).toBe('third');
    expect(store.screenPageId(race, phone)).toBe('first');

    store.holdScreenPage(race, tablet, 'first', true);
    const restarted = new LayoutsStore(new SettingsMutationLog());
    restarted.setLayouts(
      store.layouts.map((layout) => decodeLayout(encodeLayout(layout))),
      race.id
    );
    const restored = restarted.liveLayout!;
    expect(restarted.screenPageId(restored, restored.monitors[0])).toBe(
      'third'
    );

    restarted.deleteScreenPage(restored, restored.monitors[0], 'third');
    expect(restarted.screenPageId(restored, restored.monitors[0])).toBe(
      'first'
    );
  });

  it('skips screens with one page when cycling the paging target', () => {
    const store = new LayoutsStore(new SettingsMutationLog());
    const thirdDisplay = { ...SECOND_DISPLAY, name: 'DISPLAY3' };
    store.setLayouts(
      [layoutNamed('race', [DISPLAY, SECOND_DISPLAY, thirdDisplay])],
      'race'
    );
    const layout = store.editingLayout!;
    expect(store.pagingTargetMonitor).toBeUndefined();
    store.addScreenPage(layout.monitors[0]);
    store.addScreenPage(layout.monitors[2]);

    expect(store.pagingTargetMonitor?.name).toBe(DISPLAY.name);
    store.cyclePagingScreen(1);
    expect(store.pagingTargetMonitor?.name).toBe(thirdDisplay.name);
    store.cyclePagingScreen(1);
    expect(store.pagingTargetMonitor?.name).toBe(DISPLAY.name);
    store.cyclePagingScreen(-1);
    expect(store.pagingTargetMonitor?.name).toBe(thirdDisplay.name);
  });

  it('cycles each screen independently and restores the underlying page on release', () => {
    const store = new LayoutsStore(new SettingsMutationLog());
    store.setLayouts([layoutNamed('race', [DISPLAY, SECOND_DISPLAY])], 'race');
    const layout = store.editingLayout!;
    const [main, side] = layout.monitors;

    store.addScreenPage(main);
    const secondPage = store.screenPageId(layout, main);
    expect(store.screenPageId(layout, side)).toBe('first');
    store.cycleScreenPage(layout, main, 1);
    expect(store.screenPageId(layout, main)).toBe('first');
    store.holdScreenPage(layout, main, secondPage, true);
    expect(store.screenPageId(layout, main)).toBe(secondPage);
    store.holdScreenPage(layout, main, secondPage, false);
    expect(store.screenPageId(layout, main)).toBe('first');
    store.cycleScreenPage(layout, main, -1);
    expect(store.screenPageId(layout, main)).toBe(secondPage);
  });
});

it('offers the same remote screen occurrence that reuse will insert', () => {
  const store = new LayoutsStore(new SettingsMutationLog());
  const first: LayoutMonitor = {
    ...DISPLAY,
    kind: 'remote',
    slug: 'tablet',
    name: 'First tablet',
  };
  const live = { ...first, name: 'Live tablet' };
  store.setLayouts(
    [
      layoutNamed('first', [first]),
      layoutNamed('live', [live]),
      layoutNamed('editing', [DISPLAY]),
    ],
    'editing'
  );
  store.setPinnedLiveLayoutId('live');

  expect(store.reusableRemoteScreens.map((screen) => screen.name)).toEqual([
    'Live tablet',
  ]);
  store.addExistingRemoteScreen('tablet');
  expect(store.monitorByName('Live tablet')?.slug).toBe('tablet');
});

/**
 * A store and the log its writes mark themselves in — the whole of what a
 * layout record needs. Nothing is stood in for, because the records reach
 * nothing: what has to touch the live map is a gesture, not a record write.
 */
const freshStore = () => {
  const mutations = new SettingsMutationLog();
  const store = new LayoutsStore(mutations);

  store.setLayouts([layoutNamed('layout-race', [DISPLAY])], 'layout-race');

  return { store, mutations };
};

describe('LayoutsStore', () => {
  it('holds the layout it was given, and the one it is pointed at', () => {
    const { store } = freshStore();

    expect(store.layouts).toHaveLength(1);
    expect(store.editingLayout?.id).toBe('layout-race');
    expect(store.byId('layout-race')?.monitors).toEqual([DISPLAY]);
  });

  it('adds a rule for any situation, then narrows it', () => {
    const { store } = freshStore();

    store.addAutoSwitchRule('layout-race');
    const [rule] = store.autoSwitchRules;
    store.updateAutoSwitchRule(rule.id, { context: 'Race', carClass: 'GT3' });

    expect(store.autoSwitchRules).toEqual([
      {
        id: rule.id,
        context: 'Race',
        carClass: 'GT3',
        carId: null,
        layoutId: 'layout-race',
      },
    ]);
  });

  it('clears the class when a rule is given a car', () => {
    const { store } = freshStore();

    store.setAutoSwitchRules([
      { ...sessionRule('Race', 'layout-race'), carClass: 'GT3' },
    ]);
    store.updateAutoSwitchRule('Race-layout-race', { carId: 156 });

    expect(store.autoSwitchRules[0]).toMatchObject({
      context: 'Race',
      carClass: null,
      carId: 156,
    });
  });

  it('adds a rule naming both a class and a car as a car rule', () => {
    const { store } = freshStore();

    store.addAutoSwitchRule('layout-race', { carClass: 'GT3', carId: 156 });

    expect(store.autoSwitchRules[0]).toMatchObject({
      carClass: null,
      carId: 156,
    });
  });

  it('clears the car when a rule is given a class', () => {
    const { store } = freshStore();

    store.setAutoSwitchRules([
      { ...sessionRule('Race', 'layout-race'), carId: 156 },
    ]);
    store.updateAutoSwitchRule('Race-layout-race', { carClass: 'GT3' });

    expect(store.autoSwitchRules[0]).toMatchObject({
      carClass: 'GT3',
      carId: null,
    });
  });

  it('refuses a rule repeating the situation of a rule on another layout', () => {
    const { store } = freshStore();
    const rules = [
      sessionRule('Race', 'layout-race'),
      sessionRule('Qualify', 'layout-quali'),
    ];

    store.setAutoSwitchRules(rules.map((entry) => ({ ...entry })));

    expect(
      store.updateAutoSwitchRule('Qualify-layout-quali', { context: 'Race' })
    ).toBe(false);
    expect(store.addAutoSwitchRule('layout-quali', { context: 'Race' })).toBe(
      false
    );
    expect(store.autoSwitchRules).toEqual(rules);
  });

  it('refuses a rule repeating the situation of a rule on the same layout', () => {
    const { store } = freshStore();

    store.setAutoSwitchRules([sessionRule(null, 'layout-race')]);

    expect(store.addAutoSwitchRule('layout-race')).toBe(false);
    expect(store.autoSwitchRules).toHaveLength(1);
  });

  it('lets a rule be updated into its own situation', () => {
    const { store } = freshStore();

    store.setAutoSwitchRules([sessionRule('Race', 'layout-race')]);

    expect(
      store.updateAutoSwitchRule('Race-layout-race', {
        context: 'Race',
        layoutId: 'layout-quali',
      })
    ).toBe(true);
    expect(store.autoSwitchRules[0].layoutId).toBe('layout-quali');
  });

  it('spans every monitor of the active layout', () => {
    const { store } = freshStore();

    store.addMonitor(SECOND_DISPLAY);

    expect(store.editingMonitorNames).toEqual(['DISPLAY1', 'DISPLAY2']);
    expect(store.desktopBounds.width).toBe(3840);
  });

  it('refuses a second monitor under a name it already has', () => {
    const { store } = freshStore();

    store.addMonitor(DISPLAY);

    expect(store.editingLayout?.monitors).toHaveLength(1);
  });
});

/**
 * The same rule the widget store's own table pins, on the other side of the
 * seam: a record write that leaves no mark never reaches disk. Every write here
 * marks the whole widget map — the records are what the widgets stand on, and
 * once one of them moves no patch describes where they are.
 */
describe('an imported layout', () => {
  it('joins the list under an id of its own, without the backgrounds of the PC it came from', () => {
    const { store } = freshStore();
    const imported: SavedLayout = {
      ...layoutNamed('layout-race', [DISPLAY]),
      name: 'From a friend',
      createdAt: 1,
      backgroundImages: { DISPLAY1: 'C:/Users/friend/race.png' },
    };

    const id = store.addImportedLayout(imported);
    const added = store.byId(id)!;

    expect(id).not.toBe('layout-race');
    expect(store.layouts).toHaveLength(2);
    expect(added.name).toBe('From a friend');
    expect(added.backgroundImages).toEqual({});
    expect(added.createdAt).toBeGreaterThan(1);
  });
});

describe('a removed layout', () => {
  it('is no longer what any session switches to', () => {
    const { store } = freshStore();

    store.setLayouts([
      layoutNamed('layout-race', [DISPLAY]),
      layoutNamed('layout-quali', [DISPLAY]),
    ]);
    store.setAutoSwitchRules([
      sessionRule('Race', 'layout-race'),
      sessionRule('Qualify', 'layout-quali'),
      sessionRule('Practice', 'layout-race'),
    ]);

    store.removeLayout('layout-race');

    expect(store.autoSwitchRules).toEqual([
      sessionRule('Qualify', 'layout-quali'),
    ]);
  });
});

describe('every layout record write leaves its mark', () => {
  type RecordWrite = {
    name: string;
    setup?: (store: LayoutsStore) => void;
    run: (store: LayoutsStore) => void;
    /** False for a write that found nothing to change. */
    marks?: boolean;
  };

  const WRITES: RecordWrite[] = [
    {
      name: 'setLayouts',
      run: (store) => store.setLayouts([layoutNamed('layout-quali', [])]),
    },
    {
      name: 'setEditingLayoutId',
      run: (store) => store.setEditingLayoutId(null),
    },
    {
      name: 'setAutoSwitchRules',
      run: (store) =>
        store.setAutoSwitchRules([sessionRule('Race', 'layout-race')]),
    },
    {
      name: 'addAutoSwitchRule',
      run: (store) => store.addAutoSwitchRule('layout-race'),
    },
    {
      name: 'updateAutoSwitchRule',
      setup: (store) =>
        store.setAutoSwitchRules([sessionRule('Race', 'layout-race')]),
      run: (store) =>
        store.updateAutoSwitchRule('Race-layout-race', { carId: 156 }),
    },
    {
      name: 'removeAutoSwitchRule',
      setup: (store) =>
        store.setAutoSwitchRules([sessionRule('Race', 'layout-race')]),
      run: (store) => store.removeAutoSwitchRule('Race-layout-race'),
    },
    {
      name: 'addLayout',
      run: (store) => store.addLayout('Quali'),
    },
    {
      name: 'renameLayout',
      run: (store) => store.renameLayout('layout-race', 'Renamed'),
    },
    {
      name: 'removeLayout',
      run: (store) => store.removeLayout('layout-race'),
    },
    {
      name: 'addImportedLayout',
      run: (store) =>
        store.addImportedLayout(layoutNamed('layout-quali', [DISPLAY])),
    },
    {
      name: 'setLayoutWidgets',
      run: (store) => store.setLayoutWidgets('layout-race', []),
    },
    {
      name: 'setMonitors',
      run: (store) => store.setMonitors('layout-race', [SECOND_DISPLAY]),
    },
    {
      name: 'addMonitor',
      run: (store) => store.addMonitor(SECOND_DISPLAY),
    },
    {
      name: 'removeMonitor',
      setup: (store) => store.addMonitor(SECOND_DISPLAY),
      run: (store) => store.removeMonitor('layout-race', 'DISPLAY2'),
    },
    {
      name: 'alignMonitorsToHardware',
      run: (store) => store.alignMonitorsToHardware([DISPLAY]),
    },
    {
      name: 'addRemoteScreen',
      run: (store) => store.addRemoteScreen('Tablet', 1280, 800),
    },
    {
      name: 'setRemoteScreenBackground',
      setup: (store) => store.addRemoteScreen('Tablet', 1280, 800),
      run: (store) => store.setRemoteScreenBackground('Tablet', 'transparent'),
    },
    {
      name: 'resizeRemoteScreen',
      setup: (store) => store.addRemoteScreen('Tablet', 1280, 800),
      run: (store) => store.resizeRemoteScreen('Tablet', 1024, 768),
    },
    {
      name: 'moveRemoteScreen',
      setup: (store) => store.addRemoteScreen('Tablet', 1280, 800),
      run: (store) => store.moveRemoteScreen('Tablet', 4000, 200),
    },
    {
      name: 'arrangeRemoteScreens',
      setup: (store) => store.addRemoteScreen('Tablet', 1280, 800),
      run: (store) => store.arrangeRemoteScreens(),
    },
    {
      name: 'setMonitorBackground',
      run: (store) => store.setMonitorBackground('DISPLAY1', 'image.png'),
    },
    {
      name: 'setActiveLayoutBackground',
      run: (store) => store.setActiveLayoutBackground('image.png'),
    },

    // A write that found nothing: no such layout, no such monitor. Marking it
    // would report an edit nobody made, and wake the save for nothing.
    {
      name: 'renameLayout — no such layout',
      run: (store) => store.renameLayout('layout-missing', 'Renamed'),
      marks: false,
    },
    {
      name: 'removeMonitor — no such monitor',
      run: (store) => store.removeMonitor('layout-race', 'DISPLAY9'),
      marks: false,
    },
  ];

  it.each(WRITES)('$name', ({ setup, run, marks = true }) => {
    const { store, mutations } = freshStore();

    setup?.(store);

    const before = mutations.changeToken;

    run(store);

    expect(mutations.changeToken > before).toBe(marks);
  });
});

// Deleting the layout on screen is the one gesture where the order of two
// writes is load-bearing: the fallback's widgets have to be in the live map
// before the mutation token moves, or the commit reaction persists the widgets
// of the layout that was just deleted over the one the driver landed on.
describe('deleting the layout that is on screen', () => {
  const MONITOR = {
    name: 'DISPLAY1',
    bounds: { x: 0, y: 0, width: 1920, height: 1080 },
  };

  const RACE_FUEL_X = 100;
  // Low enough that the fuel widget stays inside the monitor at y = x.
  const GARAGE_FUEL_X = 600;

  let rootStore: MainRoot;

  const layoutRecord = (id: string) => ({
    id,
    name: id,
    createdAt: Date.now(),
    monitors: [MONITOR],
    widgets: [],
  });

  // A detached copy, so a comparison never holds the store's own object and
  // cannot be rewritten under the assertion by a later mutation.
  const fuelPositionOf = (layoutId: string): { x: number; y: number } => {
    const record = rootStore.layouts.layouts.find(
      (layout) => layout.id === layoutId
    );
    const fuel = record?.widgets.find((widget) => widget.id === 'fuel');

    return { x: fuel!.userSettings.x, y: fuel!.userSettings.y };
  };

  beforeEach(() => {
    rootStore = new MainRoot({ skipInit: true });

    const store = rootStore.liveWidgets;

    store.setLayouts(
      [layoutRecord('layout-race'), layoutRecord('layout-garage')],
      'layout-race'
    );

    // Each layout gets its own arrangement, so "the fallback's widgets" and
    // "the deleted layout's widgets" are distinguishable afterwards.
    store.loadLayout('layout-garage');
    store.updatePosition('fuel', GARAGE_FUEL_X, GARAGE_FUEL_X);
    store.loadLayout('layout-race');
    store.updatePosition('fuel', RACE_FUEL_X, RACE_FUEL_X);
  });

  it("leaves the fallback layout's own widgets on screen", () => {
    const store = rootStore.liveWidgets;

    deleteLayout(layoutGestureStores(rootStore), 'layout-race');

    expect(rootStore.layouts.editingLayoutId).toBe('layout-garage');
    expect(store.getWidget('fuel')!.userSettings.x).toBe(GARAGE_FUEL_X);
  });

  it("persists the fallback's widgets, not the deleted layout's", () => {
    deleteLayout(layoutGestureStores(rootStore), 'layout-race');

    const persisted = buildSettings(rootStore);

    expect(persisted.layouts.map((layout) => layout.id)).toEqual([
      'layout-garage',
    ]);

    const fuel = persisted.layouts[0].monitors[0].widgets.find(
      (widget) => widget.id === 'fuel'
    )!;

    expect(fuel.frame.x).toBe(GARAGE_FUEL_X);
    expect(fuel.frame.y).toBe(GARAGE_FUEL_X);
  });

  it('leaves nothing being edited when the last layout goes', () => {
    deleteLayout(layoutGestureStores(rootStore), 'layout-garage');

    expect(() =>
      deleteLayout(layoutGestureStores(rootStore), 'layout-race')
    ).not.toThrow();
    expect(rootStore.layouts.layouts).toEqual([]);
    expect(rootStore.layouts.editingLayoutId).toBeNull();
  });

  it('leaves the live map untouched when another layout is deleted', () => {
    const store = rootStore.liveWidgets;
    const before = fuelPositionOf('layout-race');

    deleteLayout(layoutGestureStores(rootStore), 'layout-garage');

    expect(rootStore.layouts.editingLayoutId).toBe('layout-race');
    expect(store.getWidget('fuel')!.userSettings.x).toBe(RACE_FUEL_X);
    expect(fuelPositionOf('layout-race')).toEqual(before);
  });

  it('clears a pin that the editor left on the deleted layout', () => {
    // The editor opens on the live layout and is then pointed at another one,
    // which pins 'layout-race' as the one the overlay keeps showing.
    rootStore.layoutEditor.setOpen(true);
    rootStore.layoutEditor.switchLayout('layout-garage');

    expect(rootStore.layouts.pinnedLiveLayoutId).toBe('layout-race');

    deleteLayout(layoutGestureStores(rootStore), 'layout-race');

    expect(rootStore.layouts.pinnedLiveLayoutId).toBeNull();
    expect(rootStore.layouts.liveLayoutId).toBe('layout-garage');
  });
});

describe('the screens of a layout that have something to draw', () => {
  let rootStore: MainRoot;
  const SECOND_MONITOR_X = 1920;

  beforeEach(() => {
    rootStore = new MainRoot({ skipInit: true });
    rootStore.liveWidgets.setLayouts(
      [
        {
          id: 'layout-multi',
          name: 'Multi',
          createdAt: Date.now(),
          monitors: [
            {
              name: 'DISPLAY1',
              bounds: { x: 0, y: 0, width: 1920, height: 1080 },
            },
            {
              name: 'DISPLAY2',
              bounds: {
                x: SECOND_MONITOR_X,
                y: 0,
                width: 1920,
                height: 1080,
              },
            },
          ],
          widgets: [],
        },
      ],
      'layout-multi'
    );

    for (const widget of rootStore.liveWidgets.allWidgets) {
      rootStore.liveWidgets.setWidgetEnabled(widget.id, false);
    }
  });

  it('lists no monitor while every widget is disabled', () => {
    expect(rootStore.liveWidgets.populatedMonitorNames).toEqual([]);
  });

  it('lists only the monitor the enabled widget sits on', () => {
    const [widget] = rootStore.liveWidgets.allWidgets;

    rootStore.liveWidgets.setWidgetEnabled(widget.id, true);
    rootStore.liveWidgets.updatePosition(widget.id, 0, 0);

    expect(rootStore.liveWidgets.populatedMonitorNames).toEqual(['DISPLAY1']);

    rootStore.liveWidgets.moveWidgetToMonitor(widget.id, 'DISPLAY2');

    expect(rootStore.liveWidgets.populatedMonitorNames).toEqual(['DISPLAY2']);
  });
});

describe('remote screen geometry', () => {
  let rootStore: MainRoot;
  const REMOTE_X = 2500;

  beforeEach(() => {
    rootStore = new MainRoot({ skipInit: true });
    rootStore.liveWidgets.setLayouts(
      [
        {
          id: 'layout-remote',
          name: 'Remote',
          createdAt: Date.now(),
          monitors: [
            {
              name: 'DISPLAY1',
              bounds: { x: 0, y: 0, width: 1920, height: 1080 },
            },
            {
              name: 'Tablet',
              kind: 'remote',
              slug: 'tablet',
              bounds: { x: REMOTE_X, y: 0, width: 400, height: 300 },
            },
          ],
          widgets: [],
        },
      ],
      'layout-remote'
    );
  });

  const remoteBounds = () =>
    rootStore.layouts.editingLayout?.monitors.find(
      (monitor) => monitor.name === 'Tablet'
    )?.bounds;

  it('slides a screen clear of the display when fitting it to a device grows it over one', () => {
    rootStore.layouts.resizeRemoteScreen('Tablet', 1280, 800);

    const bounds = remoteBounds();

    expect(bounds?.width).toBe(1280);
    expect(bounds?.x).toBeGreaterThanOrEqual(1920);
  });

  it('carries the screen widgets along when the fit displaces it', () => {
    const [widget] = rootStore.liveWidgets.allWidgets;

    rootStore.liveWidgets.setWidgetEnabled(widget.id, true);
    rootStore.liveWidgets.moveWidgetToMonitor(widget.id, 'Tablet');

    const before = widget.userSettings.x;

    rootStore.layouts.resizeRemoteScreen('Tablet', 1280, 800);

    const bounds = remoteBounds();

    expect(widget.userSettings.x - before).toBe((bounds?.x ?? 0) - REMOTE_X);
  });

  it('refuses a drag that would land the screen on another one', () => {
    rootStore.layouts.moveRemoteScreen('Tablet', 0, 0);

    expect(remoteBounds()?.x).toBe(REMOTE_X);
  });

  it('moves the screen widgets with a drag', () => {
    const [widget] = rootStore.liveWidgets.allWidgets;

    rootStore.liveWidgets.setWidgetEnabled(widget.id, true);
    rootStore.liveWidgets.moveWidgetToMonitor(widget.id, 'Tablet');

    const before = widget.userSettings.y;

    rootStore.layouts.moveRemoteScreen('Tablet', REMOTE_X, 2000);

    expect(widget.userSettings.y - before).toBe(2000);
  });
});

describe('a screen added to a layout', () => {
  let rootStore: MainRoot;

  beforeEach(() => {
    rootStore = new MainRoot({ skipInit: true });
    rootStore.liveWidgets.setLayouts(
      [
        {
          id: 'layout-race',
          name: 'Race',
          createdAt: 0,
          monitors: [
            {
              name: 'DISPLAY1',
              bounds: { x: 0, y: 0, width: 1920, height: 1080 },
            },
          ],
          widgets: [],
        },
      ],
      'layout-race'
    );
  });

  const screenNamed = (name: string) =>
    rootStore.layouts.editingLayout!.monitors.find(
      (monitor) => monitor.name === name
    )!;

  // The only thing that separates a browser source from a tablet: what the page
  // paints behind the widgets. Everything else about the screen is the same.
  it('carries the background it was created with', () => {
    rootStore.layouts.addRemoteScreen('Stream', 1920, 1080, 'transparent');

    expect(screenNamed('Stream').background).toBe('transparent');
  });

  it('leaves the ground to the default until it is set', () => {
    rootStore.layouts.addRemoteScreen('Tablet', 1280, 800);

    expect(screenNamed('Tablet').background).toBeUndefined();
    expect(screenNamed('Tablet').fittedToDevice).toBeFalsy();

    rootStore.layouts.setRemoteScreenBackground('Tablet', 'transparent');

    expect(screenNamed('Tablet').background).toBe('transparent');
  });

  it('aggregates all remote screens across all layouts with context metadata', () => {
    const layout1Id = rootStore.layouts.addLayout('Race Layout');
    rootStore.layouts.setEditingLayoutId(layout1Id);
    rootStore.layouts.addRemoteScreen('Dash', 1280, 800);

    const layout2Id = rootStore.layouts.addLayout('Quali Layout');
    rootStore.layouts.setEditingLayoutId(layout2Id);
    rootStore.layouts.addRemoteScreen('LapScreen', 1920, 1080);

    rootStore.layouts.setAutoSwitchRules([
      sessionRule('Race', layout1Id),
      sessionRule('Qualify', layout2Id),
      sessionRule(null, layout2Id),
    ]);
    rootStore.layouts.setPinnedLiveLayoutId(layout1Id);

    const all = rootStore.layouts.allRemoteScreens;
    expect(all).toHaveLength(2);

    const dash = all.find((d) => d.screen.name === 'Dash');
    expect(dash).toBeDefined();
    expect(dash?.layoutId).toBe(layout1Id);
    expect(dash?.layoutName).toBe('Race Layout');
    expect(dash?.isLive).toBe(true);
    expect(dash?.sessionContexts).toEqual(['Race']);

    const lap = all.find((d) => d.screen.name === 'LapScreen');
    expect(lap).toBeDefined();
    expect(lap?.layoutId).toBe(layout2Id);
    expect(lap?.layoutName).toBe('Quali Layout');
    expect(lap?.isLive).toBe(false);
    expect(lap?.sessionContexts).toEqual(['Qualify']);

    // Test modifying screen on a non-editing layout
    rootStore.layouts.setEditingLayoutId(layout1Id);
    rootStore.layouts.setRemoteScreenBackground(
      'LapScreen',
      '#ff0000',
      layout2Id
    );
    expect(
      rootStore.layouts
        .byId(layout2Id)
        ?.monitors.find((m) => m.name === 'LapScreen')?.background
    ).toBe('#ff0000');

    rootStore.layouts.resizeRemoteScreen('LapScreen', 800, 600, layout2Id);
    expect(
      rootStore.layouts
        .byId(layout2Id)
        ?.monitors.find((m) => m.name === 'LapScreen')?.bounds.width
    ).toBe(800);
  });

  it('groups remote screens by slug and supports reusing across layouts', () => {
    const layout1Id = rootStore.layouts.addLayout('Race');
    rootStore.layouts.setEditingLayoutId(layout1Id);
    rootStore.layouts.addRemoteScreen('Wheel Tablet', 1280, 800, '#000000');

    const layout2Id = rootStore.layouts.addLayout('Quali');
    rootStore.layouts.setEditingLayoutId(layout2Id);

    // In layout 2, "Wheel Tablet" should be available to reuse
    const reusable = rootStore.layouts.reusableRemoteScreens;
    expect(reusable).toHaveLength(1);
    expect(reusable[0].slug).toBe('wheel-tablet');
    expect(reusable[0].name).toBe('Wheel Tablet');

    // Reuse it in layout 2
    rootStore.layouts.addExistingRemoteScreen('wheel-tablet');
    const layout2Screen = rootStore.layouts
      .byId(layout2Id)
      ?.monitors.find((m) => m.slug === 'wheel-tablet');
    expect(layout2Screen).toBeDefined();
    expect(layout2Screen?.name).toBe('Wheel Tablet');
    expect(layout2Screen?.bounds.width).toBe(1280);
    expect(layout2Screen?.bounds.height).toBe(800);
    expect(layout2Screen?.background).toBe('#000000');

    // Now it should no longer be in reusableRemoteScreens for layout 2
    expect(rootStore.layouts.reusableRemoteScreens).toHaveLength(0);

    // Check groupedRemoteScreens
    rootStore.layouts.setPinnedLiveLayoutId(layout1Id);
    const groups = rootStore.layouts.groupedRemoteScreens;
    expect(groups).toHaveLength(1);
    expect(groups[0].slug).toBe('wheel-tablet');
    expect(groups[0].isLive).toBe(true);
    expect(groups[0].activeLayoutName).toBe('Race');
    expect(groups[0].layouts).toHaveLength(2);

    // Update background by slug across all layouts
    rootStore.layouts.setRemoteScreenBackgroundBySlug(
      'wheel-tablet',
      'transparent'
    );
    expect(
      rootStore.layouts
        .byId(layout1Id)
        ?.monitors.find((m) => m.slug === 'wheel-tablet')?.background
    ).toBe('transparent');
    expect(
      rootStore.layouts
        .byId(layout2Id)
        ?.monitors.find((m) => m.slug === 'wheel-tablet')?.background
    ).toBe('transparent');

    // An explicit size skips first-connect fitting across all shared layouts.
    expect(layout2Screen?.fittedToDevice).toBeFalsy();
    rootStore.layouts.resizeRemoteScreenBySlug('wheel-tablet', 1920, 1080);
    expect(
      rootStore.layouts
        .byId(layout1Id)
        ?.monitors.find((m) => m.slug === 'wheel-tablet')
    ).toMatchObject({ bounds: { width: 1920 }, fittedToDevice: true });
    expect(
      rootStore.layouts
        .byId(layout2Id)
        ?.monitors.find((m) => m.slug === 'wheel-tablet')
    ).toMatchObject({ bounds: { width: 1920 }, fittedToDevice: true });
  });

  it('generates a slug unique across all saved layouts when adding a new remote screen', () => {
    const layout1Id = rootStore.layouts.addLayout('Layout 1');
    rootStore.layouts.setEditingLayoutId(layout1Id);
    rootStore.layouts.addRemoteScreen('Dash', 1280, 800);

    const firstSlug = rootStore.layouts
      .byId(layout1Id)
      ?.monitors.find((m) => m.name === 'Dash')?.slug;
    expect(firstSlug).toBe('dash');

    const layout2Id = rootStore.layouts.addLayout('Layout 2');
    rootStore.layouts.setEditingLayoutId(layout2Id);
    rootStore.layouts.addRemoteScreen('Dash', 1280, 800);

    const secondSlug = rootStore.layouts
      .byId(layout2Id)
      ?.monitors.find((m) => m.name === 'Dash')?.slug;
    expect(secondSlug).toBe('dash-2');
  });
});
