import { makeAutoObservable, runInAction } from 'mobx';

import type {
  RecentSession,
  SessionFilter,
  SessionKind,
  SessionPage,
} from '@shared/contracts/generated/bindings';

import {
  SESSION_KINDS,
  type AppSettings,
  type QuickSessionPeriod,
} from '@entities/app-settings/app-settings.store';

type SessionPeriod = QuickSessionPeriod | 'range';
type TableSettings = Pick<AppSettings, 'statsSessionFilters'>;

const PERIOD_DAYS: Record<QuickSessionPeriod, number | null> = {
  '7d': 7,
  '30d': 30,
  '90d': 90,
  all: null,
};

const SECONDS_PER_DAY = 24 * 60 * 60;
const MS_PER_SECOND = 1000;

/** A date range picked, local midnights, unix seconds; the end is inclusive. */
export interface PickedRange {
  fromS: number;
  /** The start of the last day in the range. */
  lastDayS: number;
}

/** What the store asks the backend through. */
export type SessionsPageLoader = (
  filter: SessionFilter,
  page: number
) => Promise<SessionPage>;

/**
 * The filter in force and the page it asks for. `nowS` is when a quick
 * period counts back from.
 */
export const sessionFilterOf = (
  state: {
    period: SessionPeriod;
    range: PickedRange | null;
    text: string;
    kinds: SessionKind[];
    withBots: boolean;
  },
  nowS: number
): SessionFilter => {
  let fromS: number | null = null;
  let toS: number | null = null;

  if (state.period === 'range' && state.range !== null) {
    fromS = state.range.fromS;
    toS = state.range.lastDayS + SECONDS_PER_DAY;
  } else if (state.period !== 'range') {
    const days = PERIOD_DAYS[state.period];
    fromS = days === null ? null : nowS - days * SECONDS_PER_DAY;
  }

  return {
    fromS,
    toS,
    text: state.text,
    kinds: SESSION_KINDS.filter((kind) => state.kinds.includes(kind)),
    withBots: state.withBots,
  };
};

/**
 * The session table's filters and the page the backend served for it.
 */
export class SessionsTableStore {
  range: PickedRange | null = null;
  text = '';
  page = 0;

  rows: RecentSession[] = [];
  total = 0;
  pageSize = 0;
  loaded = false;

  /** Answers older than the latest request are dropped. */
  private requestId = 0;

  constructor(
    private loadPage: SessionsPageLoader,
    private settings: {
      appSettings: TableSettings;
      update(patch: TableSettings): void;
    }
  ) {
    makeAutoObservable<
      SessionsTableStore,
      'loadPage' | 'requestId' | 'settings'
    >(this, {
      loadPage: false,
      requestId: false,
      settings: false,
    });
  }

  get period(): SessionPeriod {
    return this.range === null
      ? this.settings.appSettings.statsSessionFilters.period
      : 'range';
  }

  get kinds(): SessionKind[] {
    return this.settings.appSettings.statsSessionFilters.kinds;
  }

  get withBots(): boolean {
    return this.settings.appSettings.statsSessionFilters.withBots;
  }

  get filter(): SessionFilter {
    return sessionFilterOf(this, Date.now() / MS_PER_SECOND);
  }

  setPeriod(period: QuickSessionPeriod) {
    this.range = null;
    this.updatePreferences({ period });
    this.reloadFromFirstPage();
  }

  /** `null` clears the range back to the whole history. */
  setRange(range: PickedRange | null) {
    this.range = range;
    this.updatePreferences({ period: 'all' });
    this.reloadFromFirstPage();
  }

  setText(text: string) {
    this.text = text;
    this.reloadFromFirstPage();
  }

  toggleKind(kind: SessionKind) {
    const kinds = this.kinds.includes(kind)
      ? this.kinds.filter((shown) => shown !== kind)
      : [...this.kinds, kind];
    this.updatePreferences({ kinds });
    this.reloadFromFirstPage();
  }

  setWithBots(withBots: boolean) {
    this.updatePreferences({ withBots });
    this.reloadFromFirstPage();
  }

  /** 0 first. */
  setPage(page: number) {
    this.page = page;
    void this.reload();
  }

  /** Asks for the current page again: a file was read, or the filter moved. */
  async reload() {
    this.requestId += 1;
    const requestId = this.requestId;

    try {
      const served = await this.loadPage(this.filter, this.page);

      if (requestId !== this.requestId) {
        return;
      }

      runInAction(() => {
        this.rows = served.rows;
        this.total = served.total;
        this.page = served.page;
        this.pageSize = served.pageSize;
        this.loaded = true;
      });
    } catch (error) {
      console.error('Sessions page not loaded', error);
    }
  }

  private reloadFromFirstPage() {
    this.page = 0;
    void this.reload();
  }

  private updatePreferences(
    patch: Partial<AppSettings['statsSessionFilters']>
  ) {
    this.settings.update({
      statsSessionFilters: {
        ...this.settings.appSettings.statsSessionFilters,
        ...patch,
      },
    });
  }
}
