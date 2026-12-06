export const isMainWindowWatched = () =>
  document.visibilityState === 'visible' && document.hasFocus();
