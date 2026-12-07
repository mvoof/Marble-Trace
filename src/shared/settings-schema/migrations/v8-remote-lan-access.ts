import { asObject } from '../blob';
import type { Migration, SettingsBlob } from '../types';

export const v8RemoteLanAccess: Migration = {
  to: 8,
  describe:
    'Remote sharing enables LAN access; existing local-only sharing is disabled',
  migrate: (blob: SettingsBlob): SettingsBlob => {
    const app = asObject(blob['app']);

    if (!app || !('remoteLan' in app)) {
      return blob;
    }

    const { remoteLan, ...appSettings } = app;

    if (remoteLan === false && appSettings['remoteEnabled'] === true) {
      appSettings['remoteEnabled'] = false;
    }

    return { ...blob, app: appSettings };
  },
};
