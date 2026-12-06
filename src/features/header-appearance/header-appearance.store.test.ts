import { observable } from 'mobx';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HeaderAppearanceStore } from './header-appearance.store';

const createSettings = () => ({
  appSettings: observable({ headerAnimation: true }),
});

const stubPreferences = (preferences = new Map<string, string>()) => {
  vi.stubGlobal('window', {
    localStorage: {
      getItem: (key: string) => preferences.get(key),
      setItem: (key: string, value: string) => preferences.set(key, value),
    },
  });
};

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('header appearance', () => {
  it('switches at the local December and January boundaries in automatic mode', () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 10, 30, 23, 59));
    const appearance = new HeaderAppearanceStore(createSettings());

    expect(appearance.mode).toBe('auto');
    expect(appearance.animation).toBe('wave');

    vi.setSystemTime(new Date(2026, 11, 1));
    appearance.refreshDate();
    expect(appearance.animation).toBe('holiday');

    vi.setSystemTime(new Date(2027, 0, 15, 23, 59));
    appearance.refreshDate();
    expect(appearance.animation).toBe('holiday');

    vi.setSystemTime(new Date(2027, 0, 16));
    appearance.refreshDate();
    expect(appearance.animation).toBe('wave');
  });

  it('uses the selected style outside its normal season and remembers it across launches', () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2027, 5, 1));
    stubPreferences();
    const settings = createSettings();
    const appearance = new HeaderAppearanceStore(settings);

    appearance.setMode('holiday');
    expect(appearance.animation).toBe('holiday');
    expect(new HeaderAppearanceStore(settings).animation).toBe('holiday');

    vi.setSystemTime(new Date(2027, 11, 1));
    appearance.refreshDate();
    appearance.setMode('wave');
    expect(appearance.animation).toBe('wave');
  });

  it('turns the active style off without discarding the selection', () => {
    stubPreferences();
    const settings = createSettings();
    const appearance = new HeaderAppearanceStore(settings);
    appearance.setMode('holiday');

    settings.appSettings.headerAnimation = false;
    expect(appearance.animation).toBe('off');
    expect(appearance.mode).toBe('holiday');

    settings.appSettings.headerAnimation = true;
    expect(appearance.animation).toBe('holiday');
  });

  it('keeps the previous disabled holiday preference as the wave', () => {
    stubPreferences(new Map([['marble-trace:seasonal-header', 'false']]));

    expect(new HeaderAppearanceStore(createSettings()).mode).toBe('wave');
  });

  it('restores holiday options on the next launch', () => {
    stubPreferences();
    const settings = createSettings();
    const appearance = new HeaderAppearanceStore(settings);

    appearance.updateHolidayOptions({
      lightMode: 'twinkle',
      edgesOnly: true,
      cursorTrail: false,
    });

    expect(new HeaderAppearanceStore(settings).holidayOptions).toMatchObject({
      lightMode: 'twinkle',
      edgesOnly: true,
      cursorTrail: false,
    });
  });
});
