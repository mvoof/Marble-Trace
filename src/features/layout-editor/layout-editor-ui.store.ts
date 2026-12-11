import { makeAutoObservable, reaction } from 'mobx';

import {
  deleteBackgroundImage,
  saveBackgroundImage,
} from '@entities/layout/layout-background';
import type { LayoutsStore } from '@entities/layout/layouts.store';
import type { WidgetDefaultConfig } from '@shared/contracts/widget-settings';

const DEFAULT_IMAGE_EXTENSION = 'png';

const widgetListKeyOf = (monitorName: string, type: string): string =>
  JSON.stringify([monitorName, type]);

/**
 * The editor's three views: every screen at once on the page, one screen
 * filling the app window, or one filling the real monitor.
 */
export type EditorViewMode = 'overview' | 'fullSize' | 'fullscreen';

/** What the editor's view reads and writes of the layout records. */
export type LayoutEditorUiLayouts = Pick<
  LayoutsStore,
  'editingLayoutId' | 'editingLayout' | 'setMonitorBackground'
>;

/**
 * What the layout editor shows, as opposed to the layout it edits: the
 * selected widget, the screen in focus, the preview scenario, the drawers and
 * the pinned ratios. A store rather than component state, so it survives the
 * editor being remounted and the canvas, the panel and the inspector read the
 * same values without passing them down.
 */
export class LayoutEditorUiStore {
  selectedWidgetId: string | null = null;
  /** The preview scenario the canvas draws its widgets against. */
  scenarioId: string;
  /**
   * Which screen fills the canvas. Null shows every monitor of the layout at
   * once — needed to drag widgets between screens, useless for fine work.
   */
  focusedMonitorName: string | null = null;
  /**
   * How the editor is laid out. Outside fullscreen it follows the focus: no
   * screen in focus is the overview, one is full size. Fullscreen shows
   * whatever is in focus, every screen included, as it always has.
   */
  viewMode: EditorViewMode = 'overview';
  /** The widget list's drawer, when the canvas fills the view. */
  isPanelOpen = false;
  /** The inspector's drawer, when the canvas fills the view. */
  isInspectorOpen = false;
  private lastScreenSettingsMonitorName: string | null = null;
  private isScreenSettingsShown = false;

  showScreenSettings(monitorName: string | null) {
    this.isScreenSettingsShown = monitorName !== null;

    if (monitorName !== null) {
      this.lastScreenSettingsMonitorName = monitorName;
      this.setInspectorOpen(true);
    }
  }

  get defaultScreenSettingsMonitorName(): string | null {
    const monitors = this.layouts.editingLayout?.monitors ?? [];

    return (
      this.selectedWidgetMonitorName ??
      monitors.find((monitor) => monitor.name === this.focusedMonitorName)
        ?.name ??
      monitors.find(
        (monitor) => monitor.name === this.lastScreenSettingsMonitorName
      )?.name ??
      monitors[0]?.name ??
      null
    );
  }

  private get selectedWidgetMonitorName(): string | null {
    const widget = this.selectedWidgetId
      ? this.liveWidgets.getWidget(this.selectedWidgetId)
      : undefined;

    return (
      this.layouts.editingLayout?.monitors.find(
        (monitor) => monitor.name === widget?.monitor
      )?.name ?? null
    );
  }

  get screenSettingsMonitorName(): string | null {
    if (!this.isScreenSettingsShown) {
      return null;
    }

    return (
      this.layouts.editingLayout?.monitors.find(
        (monitor) => monitor.name === this.lastScreenSettingsMonitorName
      )?.name ?? this.defaultScreenSettingsMonitorName
    );
  }
  isUploadingBackground = false;
  /**
   * Whether the monitor arrangement is drawn above the canvas. Hidden, the
   * canvas takes its height. Kept while the app runs, never in the settings
   * file.
   */
  isArrangementShown = false;
  /** Widgets whose resize keeps their shape, by id. */
  private lockedRatios = new Set<string>();
  /**
   * Widgets hidden from the widget list itself, by monitor and type: the
   * list goes on showing them so their eye can bring them back. Forgotten
   * when the editor closes or another layout opens.
   */
  private widgetListKeeps = new Set<string>();

  private readonly stopFollowingLayout: () => void;

  constructor(
    private readonly layouts: LayoutEditorUiLayouts,
    defaultScenarioId: string,
    private readonly liveWidgets: {
      getWidget(id: string): Pick<WidgetDefaultConfig, 'monitor'> | undefined;
    }
  ) {
    this.scenarioId = defaultScenarioId;

    makeAutoObservable<
      LayoutEditorUiStore,
      'stopFollowingLayout' | 'layouts' | 'liveWidgets'
    >(
      this,
      { stopFollowingLayout: false, layouts: false, liveWidgets: false },
      { autoBind: true }
    );

    // A selection belongs to the layout it was made in.
    this.stopFollowingLayout = reaction(
      () => layouts.editingLayoutId,
      () => {
        this.selectWidget(null);
        this.showScreenSettings(null);
        this.lastScreenSettingsMonitorName = null;
        this.forgetWidgetListKeeps();
      }
    );
  }

  dispose() {
    this.stopFollowingLayout();
  }

  selectWidget(id: string | null) {
    this.selectedWidgetId = id === '' ? null : id;
    const monitorName = this.selectedWidgetMonitorName;

    if (monitorName !== null) {
      this.lastScreenSettingsMonitorName = monitorName;
    }
  }

  setScenario(id: string) {
    this.scenarioId = id;
  }

  /** Outside fullscreen, picking a screen goes full size on it. */
  focusMonitor(name: string | null) {
    this.focusedMonitorName = name;

    if (this.viewMode !== 'fullscreen') {
      this.setViewMode(this.viewModeForFocus);
    }
  }

  showOverview() {
    this.focusMonitor(null);
  }

  /** Full size on the screen in focus, or on the first one if none is. */
  showFullSize() {
    const monitorName =
      this.focusedMonitorName ?? this.layouts.editingLayout?.monitors[0]?.name;

    if (monitorName) {
      this.focusedMonitorName = monitorName;
      this.setViewMode('fullSize');
    }
  }

  /**
   * Follows the document's fullscreen state, which the browser owns: Escape
   * leaves it without asking. Leaving lands on whatever the focus calls for.
   */
  setFullscreen(isFullscreen: boolean) {
    if (isFullscreen) {
      this.setViewMode('fullscreen');
    } else {
      this.setViewMode(this.viewModeForFocus);
    }
  }

  get isFullscreen(): boolean {
    return this.viewMode === 'fullscreen';
  }

  get isFullSize(): boolean {
    return this.viewMode === 'fullSize';
  }

  /**
   * Whether the canvas fills the view — full size or fullscreen — with the
   * toolbar floating over it and the side panels as drawers.
   */
  get isCanvasOnly(): boolean {
    return this.viewMode !== 'overview';
  }

  /** What the focus calls for outside fullscreen. */
  private get viewModeForFocus(): EditorViewMode {
    return this.focusedMonitorName === null ? 'overview' : 'fullSize';
  }

  /** The overview docks the panels; the widget drawer is not left open. */
  private setViewMode(viewMode: EditorViewMode) {
    this.viewMode = viewMode;

    if (viewMode === 'overview') {
      this.isPanelOpen = false;
    }
  }

  setPanelOpen(isOpen: boolean) {
    this.isPanelOpen = isOpen;
  }

  setInspectorOpen(isOpen: boolean) {
    this.isInspectorOpen = isOpen;
  }

  setArrangementShown(isShown: boolean) {
    this.isArrangementShown = isShown;
  }

  setUploadingBackground(isUploading: boolean) {
    this.isUploadingBackground = isUploading;
  }

  isRatioLocked(widgetId: string | null): boolean {
    return widgetId !== null && this.lockedRatios.has(widgetId);
  }

  toggleRatioLock(widgetId: string) {
    if (this.lockedRatios.has(widgetId)) {
      this.lockedRatios.delete(widgetId);
    } else {
      this.lockedRatios.add(widgetId);
    }
  }

  keepInWidgetList(monitorName: string, type: string) {
    this.widgetListKeeps.add(widgetListKeyOf(monitorName, type));
  }

  /** A widget taken off the monitor: its row goes, hidden or not. */
  forgetInWidgetList(monitorName: string, type: string) {
    this.widgetListKeeps.delete(widgetListKeyOf(monitorName, type));
  }

  isKeptInWidgetList(monitorName: string, type: string): boolean {
    return this.widgetListKeeps.has(widgetListKeyOf(monitorName, type));
  }

  forgetWidgetListKeeps() {
    this.widgetListKeeps.clear();
  }

  /** Whether the selected widget's resize keeps its shape. */
  get isSelectedRatioLocked(): boolean {
    return this.isRatioLocked(this.selectedWidgetId);
  }

  /** The screens a widget can be sent to: every one but the screen in focus. */
  get unfocusedMonitorNames(): string[] {
    return (this.layouts.editingLayout?.monitors ?? [])
      .map((monitor) => monitor.name)
      .filter((name) => name !== this.focusedMonitorName);
  }

  /**
   * Saves the picked picture and hands it to the screen, deleting the file it
   * replaces. No file — the picker was dismissed — only ends the upload.
   */
  async setBackgroundFromFile(
    file: File | undefined,
    target: { monitorName: string; layoutId: string } | null
  ) {
    if (!file || !target || target.layoutId !== this.layouts.editingLayoutId) {
      this.setUploadingBackground(false);

      return;
    }

    const { layoutId, monitorName } = target;

    try {
      const extension = (
        file.name.split('.').pop() ?? DEFAULT_IMAGE_EXTENSION
      ).toLowerCase();
      const bytes = new Uint8Array(await file.arrayBuffer());
      const fileName = await saveBackgroundImage(layoutId, bytes, extension);

      const layout = this.layouts.editingLayout;

      if (
        this.layouts.editingLayoutId !== layoutId ||
        !layout?.monitors.some((monitor) => monitor.name === monitorName)
      ) {
        void deleteBackgroundImage(fileName);

        return;
      }

      const previous = layout.backgroundImages?.[monitorName];

      if (previous && previous !== fileName) {
        void deleteBackgroundImage(previous);
      }

      this.layouts.setMonitorBackground(monitorName, fileName);
    } catch (error) {
      console.error('Failed to save background image:', error);
    } finally {
      this.setUploadingBackground(false);
    }
  }

  clearBackground(monitorName: string) {
    const background =
      this.layouts.editingLayout?.backgroundImages?.[monitorName];

    if (!background) {
      return;
    }

    void deleteBackgroundImage(background);
    this.layouts.setMonitorBackground(monitorName, undefined);
  }
}
