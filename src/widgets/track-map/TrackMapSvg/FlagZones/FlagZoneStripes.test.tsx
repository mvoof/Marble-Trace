import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';

import { FlagZoneStripes } from './FlagZoneStripes';

it('covers the full track in the outline mask when the camera follows the player', () => {
  const markup = renderToStaticMarkup(
    <svg viewBox="-150 -10 100 60">
      <g transform="rotate(-90 -100 20)">
        <FlagZoneStripes
          zones={[{ startPct: 0.3, endPct: 0.7, isActive: true }]}
          svgPath="M -400 20 H 400"
          trackViewBox="-420 -100 840 240"
          pathLength={800}
          strokeWidth={16}
          blink={false}
          zoneStyle="outline"
        />
      </g>
    </svg>
  );

  const mask = markup.match(/<mask\b[^>]*>/)?.[0];

  expect(mask).toContain('maskUnits="userSpaceOnUse"');
  expect(mask).toContain('x="-452"');
  expect(mask).toContain('y="-132"');
  expect(mask).toContain('width="904"');
  expect(mask).toContain('height="304"');
});
