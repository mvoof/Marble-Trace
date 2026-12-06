import { afterEach, describe, expect, it, vi } from 'vitest';
import { HeaderAppearanceStore } from './header-appearance.store';

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('seasonal header appearance', () => {
  it('switches at the local December and January boundaries', () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 10, 30, 23, 59));
    const appearance = new HeaderAppearanceStore();

    expect(appearance.showGarland).toBe(false);

    vi.setSystemTime(new Date(2026, 11, 1));
    appearance.refreshDate();
    expect(appearance.showGarland).toBe(true);

    vi.setSystemTime(new Date(2027, 0, 15, 23, 59));
    appearance.refreshDate();
    expect(appearance.showGarland).toBe(true);

    vi.setSystemTime(new Date(2027, 0, 16));
    appearance.refreshDate();
    expect(appearance.showGarland).toBe(false);
  });

  it('restores a disabled preference on the next launch', () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 1));
    const preferences = new Map<string, string>();
    vi.stubGlobal('window', {
      localStorage: {
        getItem: (key: string) => preferences.get(key),
        setItem: (key: string, value: string) => preferences.set(key, value),
      },
    });

    const appearance = new HeaderAppearanceStore();
    appearance.setSeasonalAnimation(false);
    expect(appearance.showGarland).toBe(false);
    expect(new HeaderAppearanceStore().showGarland).toBe(false);

    appearance.setSeasonalAnimation(true);
    expect(new HeaderAppearanceStore().showGarland).toBe(true);
  });

  it('restores holiday options on the next launch', () => {
    const preferences = new Map<string, string>();
    vi.stubGlobal('window', {
      localStorage: {
        getItem: (key: string) => preferences.get(key),
        setItem: (key: string, value: string) => preferences.set(key, value),
      },
    });

    const appearance = new HeaderAppearanceStore();

    appearance.updateHolidayOptions({
      lightMode: 'twinkle',
      edgesOnly: true,
      cursorTrail: false,
    });

    expect(new HeaderAppearanceStore().holidayOptions).toMatchObject({
      lightMode: 'twinkle',
      edgesOnly: true,
      cursorTrail: false,
    });
  });
});
