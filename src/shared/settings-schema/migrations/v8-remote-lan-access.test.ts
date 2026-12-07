import { describe, expect, it } from 'vitest';

import { v8RemoteLanAccess } from './v8-remote-lan-access';

describe('v8 remote LAN access', () => {
  it.each([
    { remoteEnabled: true, remoteLan: false, expected: false },
    { remoteEnabled: true, remoteLan: true, expected: true },
    { remoteEnabled: false, remoteLan: false, expected: false },
    { remoteEnabled: false, remoteLan: true, expected: false },
  ])(
    'migrates sharing preferences $remoteEnabled/$remoteLan',
    ({ remoteEnabled, remoteLan, expected }) => {
      const blob = {
        schemaVersion: 7,
        app: {
          remoteEnabled,
          remoteLan,
          remoteToken: 'existing-token',
          remotePort: 8788,
        },
        layouts: [{ id: 'existing-layout' }],
      };
      const expectedBlob = {
        ...blob,
        app: {
          remoteEnabled: expected,
          remoteToken: 'existing-token',
          remotePort: 8788,
        },
      };

      const migrated = v8RemoteLanAccess.migrate(blob);

      expect(migrated).toEqual(expectedBlob);
      expect(blob.app.remoteLan).toBe(remoteLan);
      expect(v8RemoteLanAccess.migrate(migrated)).toEqual(expectedBlob);
    }
  );

  it.each([{}, { app: null }, { app: [] }, { app: { remoteEnabled: true } }])(
    'leaves settings without a legacy LAN preference unchanged: %j',
    (blob) => {
      expect(v8RemoteLanAccess.migrate(blob)).toEqual(blob);
    }
  );
});
