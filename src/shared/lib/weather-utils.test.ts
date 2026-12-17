import { describe, expect, it } from 'vitest';
import { formatTrackUsage } from './weather-utils';

describe('formatTrackUsage', () => {
  it.each([
    ['clean', 'CLEAN'],
    ['moderately low usage', 'MOD. LOW'],
    ['moderate usage', 'MODERATE'],
    ['maximum usage', 'MAX'],
    ['carry over', 'CARRY OVER'],
    ['  ', null],
    [null, null],
    [undefined, null],
  ])('formats %s without inventing a percentage', (state, expected) => {
    expect(formatTrackUsage(state)).toBe(expected);
  });
});
