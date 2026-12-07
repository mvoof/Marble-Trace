import { useWidgetSettings } from '@entities/layout/useWidgetSettings';
import { observer } from 'mobx-react-lite';

import { useBlink } from '@shared/hooks/useBlink';
import {
  DEFAULT_BLOCKS,
  buildGridData,
  type computeMatrixAxis,
} from '@widgets/led-flag/led-flag-utils';
import { getColorClass, type ColorStyles } from '../led-matrix-utils';
import { boardBlinkCycle } from '../led-blink';

import styles from './LedMatrix.module.scss';
import { useFlagsStore } from '@entities/flags/flags-context';
import type { LedFlagsSettings } from '@entities/flags/flag-display.settings-schema';

interface LedMatrixProps {
  columns: ReturnType<typeof computeMatrixAxis>;
  rows: ReturnType<typeof computeMatrixAxis>;
  splitRows?: number;
}

export const LedMatrix = observer(
  ({ columns, rows, splitRows = 18 }: LedMatrixProps) => {
    const flags = useFlagsStore();
    const { alwaysShow, animate, split } =
      useWidgetSettings<LedFlagsSettings>('led-flags');
    const { ledDisplayFlag: flag } = flags;
    const isOff = flag === 'none';

    const dpbX = split ? 3 : columns.diodesPerBlock;
    const dpbY = split ? splitRows : rows.diodesPerBlock;
    const widthBlocks = split ? 1 : columns.blocks;
    const heightBlocks = split ? 1 : rows.blocks;
    const matrixSizeX = widthBlocks * dpbX;
    const matrixSizeY = heightBlocks * dpbY;
    const stripeWidth = split ? matrixSizeY / DEFAULT_BLOCKS : dpbY;
    const innerRingEnd = Math.min(dpbX, dpbY);

    const maxRing = Math.min(
      12,
      split
        ? Math.floor((matrixSizeY - 1) / 2)
        : Math.floor((Math.min(matrixSizeX, matrixSizeY) - 1) / 2)
    );

    const boardRef = useBlink<HTMLDivElement>(
      isOff ? null : boardBlinkCycle(flag, animate, maxRing)
    );

    if (!alwaysShow && isOff) {
      return null;
    }

    const gridData = buildGridData(
      dpbX,
      dpbY,
      widthBlocks,
      heightBlocks,
      !!split
    );

    const checkerSize = dpbX >= 8 ? 3 : dpbX >= 6 ? 2 : 1;

    return (
      <div
        ref={boardRef}
        className={`${styles.board}${animate ? ` ${styles.animate}` : ''} ${styles[`flag-${flag}`] || ''}`}
        data-split={split}
        data-size={dpbX >= 8 && !split ? 'large' : 'small'}
        data-max-ring={maxRing}
        style={
          {
            '--dpb': dpbX,
            '--dpb-x': dpbX,
            '--dpb-y': dpbY,
            '--blocks': heightBlocks,
            '--blocks-x': widthBlocks,
            '--board-gap': split ? '0px' : undefined,
            '--max-ring': maxRing,
            '--wave-width': dpbX >= 8 && !split ? 1.5 : 0.5,
            '--max-radius': Math.min(matrixSizeX, matrixSizeY) * 0.38,
          } as React.CSSProperties
        }
      >
        {gridData.map(({ diodes, key }) => (
          <div key={key} className={styles.block}>
            {diodes.map(({ gx, gy, bx, by, isCorner, key: dk }) => {
              if (isCorner) {
                return <div key={dk} className={styles.diodeHidden} />;
              }

              const colorClass = isOff
                ? ''
                : getColorClass(
                    gx,
                    gy,
                    stripeWidth,
                    flag,
                    matrixSizeX,
                    matrixSizeY,
                    styles as unknown as ColorStyles
                  );

              const edgeDistance = split
                ? Math.min(gy, matrixSizeY - 1 - gy)
                : Math.min(gx, gy, matrixSizeX - 1 - gx, matrixSizeY - 1 - gy);
              const ring = Math.min(maxRing, edgeDistance);
              const cx = matrixSizeX / 2 - 0.5;
              const cy = matrixSizeY / 2 - 0.5;
              const distCenter = Math.sqrt((gx - cx) ** 2 + (gy - cy) ** 2);
              const colParity = gx < cx ? 0 : 1;
              const checkeredParity =
                (Math.floor(gx / checkerSize) + Math.floor(gy / checkerSize)) %
                2;

              const isCenter = split
                ? ring >= maxRing - 1
                : Math.abs(bx - (widthBlocks - 1) / 2) <= 0.5 &&
                  Math.abs(by - (heightBlocks - 1) / 2) <= 0.5;
              const isInner =
                !isCenter &&
                (split
                  ? ring >= maxRing - 4 && ring < maxRing - 1
                  : edgeDistance >= innerRingEnd - 3 &&
                    edgeDistance < innerRingEnd);
              const isOuter = !isCenter && !isInner;

              const chevronVal = gy - Math.abs(gx - cx);
              const chevronParity = Math.floor((chevronVal + 100) / 3) % 2;

              return (
                <div
                  key={dk}
                  className={`${styles.diode}${colorClass ? ` ${colorClass}` : ''}`}
                  data-ring={ring}
                  data-is-center={isCenter}
                  data-is-inner={isInner}
                  data-is-outer={isOuter}
                  data-col-parity={colParity}
                  data-checkered-parity={checkeredParity}
                  style={
                    {
                      '--gx': gx,
                      '--gy': gy,
                      '--bx': bx,
                      '--by': by,
                      '--diag-parity': (gx + gy) % 2,
                      '--col-parity': colParity,
                      '--col-offset': (gx * 3) % 7,
                      '--checkered-parity': checkeredParity,
                      '--ring': ring,
                      '--dist-center': distCenter,
                      '--chevron-val': chevronVal,
                      '--chevron-parity': chevronParity,
                    } as React.CSSProperties
                  }
                />
              );
            })}
          </div>
        ))}
      </div>
    );
  }
);
