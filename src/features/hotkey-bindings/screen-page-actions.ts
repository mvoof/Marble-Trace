import { APP_OWNER } from '@shared/contracts/input-bindings';
import type { SavedLayout } from '@shared/contracts/widget-settings';
import { screenPages } from '@shared/lib/screen-pages';
import type { HotkeyAction } from './binding-types';

export const SCREEN_PAGE_ACTION_PREFIX = 'screen-pages:';
export const SCREEN_PAGE_HOLD_MS = 250;

export const screenPageActionId = (
  operation: string,
  layoutId = '',
  monitorName = '',
  pageId = ''
): string =>
  SCREEN_PAGE_ACTION_PREFIX +
  [operation, layoutId, monitorName, pageId].map(encodeURIComponent).join(':');

export const screenPageHotkeyActions = (
  layouts: SavedLayout[]
): HotkeyAction[] => {
  const action = (
    id: string,
    labelKey: string,
    target?: string
  ): HotkeyAction => ({
    id,
    owner: APP_OWNER,
    labelKey,
    target,
    kind: 'settings',
    trigger: id.startsWith(SCREEN_PAGE_ACTION_PREFIX + 'hold:')
      ? 'hold'
      : 'press',
  });

  return [
    action(screenPageActionId('next-screen'), 'nextScreen'),
    action(screenPageActionId('previous-screen'), 'previousScreen'),
    action(screenPageActionId('next'), 'nextPage'),
    action(screenPageActionId('previous'), 'previousPage'),
    ...layouts.flatMap((layout) =>
      layout.monitors.flatMap((monitor) => {
        const pages = screenPages(monitor);

        if (pages.length < 2) {
          return [];
        }

        const target = `${layout.name} · ${monitor.name}`;

        return [
          action(
            screenPageActionId('next', layout.id, monitor.name),
            'nextPage',
            target
          ),
          action(
            screenPageActionId('previous', layout.id, monitor.name),
            'previousPage',
            target
          ),
          ...pages.flatMap((page, index) => {
            const label = `${target} · ${page.name || index + 1}`;

            const actions = [
              action(
                screenPageActionId('show', layout.id, monitor.name, page.id),
                'showPage',
                label
              ),
              action(
                screenPageActionId('hold', layout.id, monitor.name, page.id),
                'holdPage',
                label
              ),
            ];

            if (page.holdToShow === undefined) {
              return actions;
            }

            return [actions[page.holdToShow ? 1 : 0]];
          }),
        ];
      })
    ),
  ];
};
