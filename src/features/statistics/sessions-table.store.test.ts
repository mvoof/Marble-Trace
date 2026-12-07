import { describe, expect, it, vi } from 'vitest';

import type {
  SessionFilter,
  SessionPage,
} from '@shared/contracts/generated/bindings';
import {
  SESSION_KINDS,
  SessionsTableStore,
  sessionFilterOf,
} from './sessions-table.store';

const DAY_S = 24 * 60 * 60;
const NOW_S = 1_000 * DAY_S;

const state = {
  period: 'all' as const,
  range: null,
  text: '',
  kinds: [...SESSION_KINDS],
  withBots: true,
};

const servedPage = (page: number): SessionPage => ({
  rows: [],
  total: 45,
  page,
  pageSize: 20,
});

describe('sessionFilterOf', () => {
  it('counts a quick period back from now, open at the end', () => {
    const filter = sessionFilterOf({ ...state, period: '30d' }, NOW_S);

    expect([filter.fromS, filter.toS]).toEqual([NOW_S - 30 * DAY_S, null]);
    expect(sessionFilterOf(state, NOW_S).fromS).toBeNull();
  });

  it('takes a picked range to the end of its last day', () => {
    const filter = sessionFilterOf(
      {
        ...state,
        period: 'range',
        range: { fromS: 10 * DAY_S, lastDayS: 12 * DAY_S },
      },
      NOW_S
    );

    expect([filter.fromS, filter.toS]).toEqual([10 * DAY_S, 13 * DAY_S]);
  });

  it('lists the kinds in a fixed order', () => {
    const filter = sessionFilterOf(
      { ...state, kinds: ['race', 'practice'] },
      NOW_S
    );

    expect(filter.kinds).toEqual(['practice', 'race']);
  });
});

describe('SessionsTableStore', () => {
  it('restores table preferences and starts a fresh search on the first page', () => {
    const preferences = new Map<string, string>();
    vi.stubGlobal('window', {
      localStorage: {
        getItem: (key: string) => preferences.get(key) ?? null,
        setItem: (key: string, value: string) => preferences.set(key, value),
      },
    });

    try {
      const loadPage = vi.fn(async () => servedPage(0));
      const store = new SessionsTableStore(loadPage);
      store.setPeriod('30d');
      store.toggleKind('race');
      store.setWithBots(false);
      store.setText('spa');
      store.setPage(2);

      const restarted = new SessionsTableStore(loadPage);
      expect(restarted.period).toBe('30d');
      expect(restarted.filter.kinds).not.toContain('race');
      expect(restarted.filter.withBots).toBe(false);
      expect(restarted.filter.text).toBe('');
      expect(restarted.page).toBe(0);

      restarted.setRange({ fromS: NOW_S - DAY_S, lastDayS: NOW_S });
      const afterRange = new SessionsTableStore(loadPage);
      expect(afterRange.period).toBe('all');
      expect(afterRange.range).toBeNull();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('goes back to the first page when the filter changes', async () => {
    const loadPage = vi.fn(async (_filter: SessionFilter, page: number) =>
      servedPage(page)
    );
    const store = new SessionsTableStore(loadPage);

    store.setPage(2);
    await vi.waitFor(() => expect(store.page).toBe(2));

    store.toggleKind('race');
    await vi.waitFor(() => expect(store.page).toBe(0));

    const [filter, page] = loadPage.mock.calls.at(-1)!;
    expect(page).toBe(0);
    expect(filter.kinds).not.toContain('race');
  });

  it('keeps only the answer to the latest request', async () => {
    let answerFirst: (page: SessionPage) => void = () => {};
    const loadPage = vi
      .fn<(filter: SessionFilter, page: number) => Promise<SessionPage>>()
      .mockImplementationOnce(
        () => new Promise((resolve) => (answerFirst = resolve))
      )
      .mockImplementationOnce(async () => ({ ...servedPage(0), total: 3 }));
    const store = new SessionsTableStore(loadPage);

    const first = store.reload();
    store.setText('spa');
    await vi.waitFor(() => expect(store.total).toBe(3));
    answerFirst({ ...servedPage(0), total: 99 });
    await first;

    expect(store.total).toBe(3);
  });
});
