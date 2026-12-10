import { makeAutoObservable } from 'mobx';

const LAYOUT_TOAST_DURATION_MS = 3000;
const PAGE_TOAST_DURATION_MS = 1800;

/**
 * The overlay's "layout switched" toast: the name of the layout that came on
 * screen, for a few seconds.
 */
export class LayoutToastStore {
  /** The layout's name while the toast shows; null once it expires. */
  message: string | null = null;
  pageId: string | null = null;

  private layoutTimeout: ReturnType<typeof setTimeout> | null = null;
  private pageTimeout: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    makeAutoObservable<LayoutToastStore, 'layoutTimeout' | 'pageTimeout'>(
      this,
      { layoutTimeout: false, pageTimeout: false },
      { autoBind: true }
    );
  }

  show(layoutName: string) {
    this.message = layoutName;

    if (this.layoutTimeout !== null) {
      clearTimeout(this.layoutTimeout);
    }

    this.layoutTimeout = setTimeout(
      () => this.expire(),
      LAYOUT_TOAST_DURATION_MS
    );
  }

  showPage(pageId: string) {
    clearTimeout(this.pageTimeout);
    this.pageId = pageId;
    this.pageTimeout = setTimeout(
      () => this.clearPage(),
      PAGE_TOAST_DURATION_MS
    );
  }

  clearPage() {
    clearTimeout(this.pageTimeout);
    this.pageTimeout = undefined;
    this.pageId = null;
  }

  private expire() {
    this.layoutTimeout = null;
    this.message = null;
  }
}
