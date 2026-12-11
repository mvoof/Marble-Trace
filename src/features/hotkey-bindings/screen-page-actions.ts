import {
  APP_OWNER,
  bindingKey,
  type BindingMap,
} from '@shared/contracts/input-bindings';
import type {
  LayoutMonitor,
  SavedLayout,
} from '@shared/contracts/widget-settings';
import { isRemoteMonitor } from '@shared/lib/remote-screen';
import { screenPages } from '@shared/lib/screen-pages';
import type { HotkeyAction } from './binding-types';

export const SCREEN_PAGE_ACTION_PREFIX = 'screen-pages:';
export const SCREEN_PAGE_HOLD_MS = 250;
export const SCREEN_PAGE_STEPS = ['previous', 'next'] as const;
type ScreenPageStep = (typeof SCREEN_PAGE_STEPS)[number];

export const screenPageActionId = (
  operation: string,
  layoutId = '',
  monitorName = '',
  pageId = ''
): string =>
  SCREEN_PAGE_ACTION_PREFIX +
  [operation, layoutId, monitorName, pageId].map(encodeURIComponent).join(':');

export const screenPagingKey = (monitor: LayoutMonitor): string | undefined =>
  isRemoteMonitor(monitor)
    ? monitor.slug && `remote:${monitor.slug}`
    : `display:${monitor.name}`;

export const screenPageStepActionId = (
  operation: ScreenPageStep,
  layoutId: string,
  monitor: LayoutMonitor
): string => {
  const key = screenPagingKey(monitor);

  return key
    ? screenPageActionId(operation, '', key)
    : screenPageActionId(operation, layoutId, monitor.name);
};

export const consolidateScreenPageBindings = (
  overrides: BindingMap,
  layouts: SavedLayout[]
): BindingMap => {
  const consolidated = { ...overrides };

  for (const layout of layouts) {
    for (const monitor of layout.monitors) {
      for (const operation of SCREEN_PAGE_STEPS) {
        const previousId = screenPageActionId(
          operation,
          layout.id,
          monitor.name
        );
        const sharedId = screenPageStepActionId(operation, layout.id, monitor);
        const previous = consolidated[previousId];

        if (previous && previousId !== sharedId) {
          const bindings = [...(consolidated[sharedId] ?? []), ...previous];
          consolidated[sharedId] = [
            ...new Map(
              bindings.map((binding) => [bindingKey(binding), binding])
            ).values(),
          ];
          delete consolidated[previousId];
        }
      }
    }
  }

  return consolidated;
};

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
  const seenSteps = new Set<string>();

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
        const steps = SCREEN_PAGE_STEPS.flatMap((operation) => {
          const id = screenPageStepActionId(operation, layout.id, monitor);

          if (seenSteps.has(id)) {
            return [];
          }

          seenSteps.add(id);
          const screenLabel =
            monitor.slug && monitor.slug !== monitor.name
              ? `${monitor.name} · ${monitor.slug}`
              : monitor.name;

          return [
            action(
              id,
              operation === 'next' ? 'nextPage' : 'previousPage',
              screenLabel
            ),
          ];
        });

        return [
          ...steps,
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
