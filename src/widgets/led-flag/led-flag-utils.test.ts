import { describe, expect, it } from 'vitest';

import { DEFAULT_MATRIX_SIDE_PX, computeMatrixAxis } from './led-flag-utils';

describe('computeMatrixAxis', () => {
  it('keeps three blocks and five diodes per block at the default size', () => {
    expect(computeMatrixAxis(DEFAULT_MATRIX_SIDE_PX)).toEqual({
      blocks: 3,
      diodesPerBlock: 5,
    });
  });

  it('adds blocks and diodes as the axis grows', () => {
    expect(computeMatrixAxis(480)).toEqual({
      blocks: 4,
      diodesPerBlock: 8,
    });
    expect(computeMatrixAxis(720)).toEqual({
      blocks: 5,
      diodesPerBlock: 10,
    });
  });
});
