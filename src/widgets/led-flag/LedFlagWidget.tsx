import { useWidgetSettings } from '@entities/layout/useWidgetSettings';
import { useEffect, useRef, useState } from 'react';
import { observer } from 'mobx-react-lite';

import {
  MIN_SINGLE_LED_PX,
  DEFAULT_MATRIX_SIDE_PX,
  computeMatrixAxis,
  computeSplitRows,
} from '@widgets/led-flag/led-flag-utils';
import { SingleLed } from './SingleLed/SingleLed';
import { LedMatrix } from './LedMatrix/LedMatrix';

import styles from './LedFlagWidget.module.scss';
import type { LedFlagsSettings } from '@entities/flags/flag-display.settings-schema';

const DEFAULT_MATRIX_AXIS = computeMatrixAxis(DEFAULT_MATRIX_SIDE_PX);

export const LedFlagWidget = observer(() => {
  const wrapperRef = useRef<HTMLDivElement>(null);
  const { split, forceSingleLed } =
    useWidgetSettings<LedFlagsSettings>('led-flags');

  const [layout, setLayout] = useState({
    columns: DEFAULT_MATRIX_AXIS,
    rows: DEFAULT_MATRIX_AXIS,
    splitRows: 18,
    isSingleLed: false,
  });

  useEffect(() => {
    const el = wrapperRef.current;

    if (!el) {
      return;
    }

    const obs = new ResizeObserver(([entry]) => {
      const smallestSide = split
        ? entry.contentRect.height
        : Math.min(entry.contentRect.width, entry.contentRect.height);

      if (smallestSide < MIN_SINGLE_LED_PX) {
        setLayout((prev) =>
          prev.isSingleLed ? prev : { ...prev, isSingleLed: true }
        );
      } else {
        const columns = split
          ? DEFAULT_MATRIX_AXIS
          : computeMatrixAxis(entry.contentRect.width);
        const rows = split
          ? DEFAULT_MATRIX_AXIS
          : computeMatrixAxis(entry.contentRect.height);
        const nextSplitRows = computeSplitRows(entry.contentRect.height);

        setLayout((prev) =>
          !prev.isSingleLed &&
          prev.columns.blocks === columns.blocks &&
          prev.columns.diodesPerBlock === columns.diodesPerBlock &&
          prev.rows.blocks === rows.blocks &&
          prev.rows.diodesPerBlock === rows.diodesPerBlock &&
          prev.splitRows === nextSplitRows
            ? prev
            : {
                isSingleLed: false,
                columns,
                rows,
                splitRows: nextSplitRows,
              }
        );
      }
    });

    obs.observe(el);

    return () => obs.disconnect();
  }, [split]);

  const content =
    forceSingleLed || layout.isSingleLed ? (
      <SingleLed />
    ) : (
      <LedMatrix
        columns={layout.columns}
        rows={layout.rows}
        splitRows={layout.splitRows}
      />
    );

  return (
    <div ref={wrapperRef} className={styles.wrapper}>
      {split ? (
        <div className={styles.splitWrapper}>
          <div className={styles.leftSlot}>{content}</div>
          <div className={styles.rightSlot}>{content}</div>
        </div>
      ) : (
        content
      )}
    </div>
  );
});
