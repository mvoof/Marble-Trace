import type {
  LayoutMonitor,
  ScreenPage,
  WidgetDefaultConfig,
} from '@shared/contracts/widget-settings';

export const FIRST_SCREEN_PAGE_ID = 'first';

const DEFAULT_PAGES: readonly ScreenPage[] = [
  { id: FIRST_SCREEN_PAGE_ID, name: '' },
];

export const screenPages = (monitor: LayoutMonitor): readonly ScreenPage[] =>
  monitor.pages?.length ? monitor.pages : DEFAULT_PAGES;

export const rememberedScreenPage = (monitor: LayoutMonitor): string => {
  const pages = screenPages(monitor);

  return (
    pages.find((page) => page.id === monitor.lastPageId)?.id ?? pages[0].id
  );
};

export const widgetScreenPage = (
  monitor: LayoutMonitor,
  widget: WidgetDefaultConfig
): string => {
  const pages = screenPages(monitor);
  const pageId = widget.pageId ?? FIRST_SCREEN_PAGE_ID;

  return pages.find((page) => page.id === pageId)?.id ?? pages[0].id;
};

export const adjacentScreenPage = (
  monitor: LayoutMonitor,
  pageId: string,
  direction: 1 | -1
): string => {
  const pages = screenPages(monitor);
  const index = Math.max(
    0,
    pages.findIndex((page) => page.id === pageId)
  );

  return pages[(index + direction + pages.length) % pages.length].id;
};
