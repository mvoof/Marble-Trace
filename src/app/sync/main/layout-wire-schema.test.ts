import { readFileSync } from 'node:fs';

import { expect, it } from 'vitest';

import { WIDGETS } from '@entities/widget/widget-catalog';
import type { SettingsShape } from '@shared/lib/widget-settings-dsl';

const wireSchemaPath = new URL(
  '../../../../crates/mt-app/src/screens/layout_exchange/tauri_fields.json',
  import.meta.url
);

it('ships the Tauri widget field types and constraints used for GPUI layout exchange', () => {
  const descriptorKeys = new Set(['kind', 'nullable', 'min', 'max', 'options']);
  const descriptors = Object.fromEntries(
    WIDGETS.map(({ id, settingsSchema }) => {
      const { shape } = settingsSchema as typeof settingsSchema & {
        shape: SettingsShape;
      };
      return [
        id,
        Object.fromEntries(
          Object.entries(shape).map(([key, field]) => [
            key,
            Object.fromEntries(
              Object.entries(field).filter(([property]) =>
                descriptorKeys.has(property)
              )
            ),
          ])
        ),
      ];
    })
  );

  expect(JSON.parse(readFileSync(wireSchemaPath, 'utf8'))).toEqual(descriptors);
});
