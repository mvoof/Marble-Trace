export const LEGACY_LOCAL_KEYS = {
  headerMode: 'marble-trace:header-animation-mode',
  holidayOptions: 'marble-trace:holiday-options',
  seasonalHeader: 'marble-trace:seasonal-header',
  analysisAutoOpen: 'analysis.currentRecording.autoOpen',
  homeWithBots: 'marble-trace:home-with-bots',
  sessionsFilters: 'marble-trace:sessions-table-filters',
};

export const clearLegacyLocalPreferences = () => {
  try {
    const storage = globalThis.window?.localStorage;

    for (const key of Object.values(LEGACY_LOCAL_KEYS)) {
      storage?.removeItem(key);
    }
  } catch (error) {
    console.warn('Legacy local preferences could not be cleared', error);
  }
};
