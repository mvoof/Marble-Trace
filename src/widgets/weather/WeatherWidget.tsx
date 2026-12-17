import { observer } from 'mobx-react-lite';

import { useWidgetSettings } from '@entities/layout/useWidgetSettings';
import { useSessionStore } from '@entities/session/session-context';
import { formatTrackUsage } from '@shared/lib/weather-utils';
import { WidgetPanel } from '@shared/ui/WidgetPanel/WidgetPanel';

import { WindCompass } from './WindCompass/WindCompass';
import { WeatherHeader } from './WeatherHeader/WeatherHeader';
import { HorizontalCondition } from './HorizontalCondition/HorizontalCondition';
import { StatsGrid } from './StatsGrid/StatsGrid';
import { ForecastBlock } from './ForecastBlock/ForecastBlock';
import { ForecastStrip } from './ForecastStrip/ForecastStrip';

import styles from './WeatherWidget.module.scss';
import type { WeatherWidgetSettings } from './settings-schema';
import { cx } from '@shared/lib/class-names';

// Matches the stacking rule in StatsGrid: two cells or fewer become one column.
const MAX_CELLS_IN_ONE_COLUMN = 2;

const HORIZONTAL_MIN_WIDTH = 320;
const TALL_MIN_WIDTH = 80;

export const WeatherWidget = observer(() => {
  const { currentSession } = useSessionStore();
  const {
    horizontal,
    showAirTemp,
    showCompass,
    showConditions,
    showForecast,
    showTrackTemp,
    showHumidity,
    showTrackWetness,
    showTrackUsage,
    showWind,
  } = useWidgetSettings<WeatherWidgetSettings>('weather');

  const trackUsage = showTrackUsage
    ? formatTrackUsage(currentSession?.trackRubberState)
    : null;
  const usageRow = trackUsage && (
    <div className={styles.usageRow}>
      <span>START USAGE</span>
      <strong>{trackUsage}</strong>
    </div>
  );
  const statsCount = [
    showTrackTemp,
    showHumidity,
    showTrackWetness,
    showWind,
  ].filter(Boolean).length;
  const hasStats = statsCount > 0;
  const hasNarrowStats = statsCount <= MAX_CELLS_IN_ONE_COLUMN;
  const hasCurrentWeather = showConditions || showAirTemp;
  const hasHorizontalTop = showCompass || hasCurrentWeather;
  const hasContentBelowTop =
    showForecast || !!trackUsage || (showCompass && hasStats);

  if (horizontal) {
    return (
      <WidgetPanel direction="column" gap={0} minWidth={HORIZONTAL_MIN_WIDTH}>
        {/*
          With the compass off, the column it held is free: the cells move up
          beside the conditions instead of keeping a row of their own, which
          takes the widget's whole lower band away.
        */}
        {hasHorizontalTop && (
          <div
            className={cx(
              styles.horizontalTop,
              showCompass ? '' : styles.horizontalTopFlush,
              hasContentBelowTop ? '' : styles.horizontalTopLast
            )}
          >
            {showCompass && (
              <div className={styles.compassSlot}>
                <WindCompass horizontal />
              </div>
            )}

            {hasCurrentWeather && <HorizontalCondition />}

            {!showCompass && hasStats && (
              <div
                className={`${styles.inlineStats} ${
                  hasNarrowStats ? styles.inlineStatsNarrow : ''
                }`}
              >
                <StatsGrid beside />
              </div>
            )}
          </div>
        )}

        {(showCompass || !hasCurrentWeather) && <StatsGrid horizontal />}
        {usageRow}

        <ForecastStrip />
      </WidgetPanel>
    );
  }

  return (
    <WidgetPanel direction="column" gap={0} minWidth={TALL_MIN_WIDTH}>
      {/* The slot carries the dial's inset, so with no dial it must go too. */}
      {showCompass && (
        <div className={styles.tallCompassSlot}>
          <WindCompass />
        </div>
      )}

      <WeatherHeader />

      <StatsGrid />
      {usageRow}

      <ForecastBlock />
    </WidgetPanel>
  );
});
