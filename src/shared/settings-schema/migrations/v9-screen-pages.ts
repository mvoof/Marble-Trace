import { asArray, asObject } from '../blob';
import type { Migration } from '../types';

export const v9ScreenPages: Migration = {
  to: 9,
  describe: 'Create a first page for each layout monitor',
  migrate: (blob) => {
    if (!Array.isArray(blob.layouts)) {
      return blob;
    }

    return {
      ...blob,
      layouts: blob.layouts.map((layout: unknown) => {
        const record = asObject(layout);

        if (!record || !Array.isArray(record.monitors)) {
          return layout;
        }

        return {
          ...record,
          monitors: asArray<unknown>(record.monitors).map((monitor) => {
            const screen = asObject(monitor);

            return screen
              ? { ...screen, pages: [{ id: 'first', name: '' }] }
              : monitor;
          }),
        };
      }),
    };
  },
};
