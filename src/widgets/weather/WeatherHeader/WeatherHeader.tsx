import { useWidgetSettings } from '@entities/layout/useWidgetSettings';
import { observer } from 'mobx-react-lite';

import { convertTemp, tempUnit } from '@shared/lib/telemetry-format';
import { parseWeekendFloat, getSkiesLabel } from '@shared/lib/weather-utils';
import { useEnvironmentStore } from '@entities/environment/environment-context';
import { useSessionStore } from '@entities/session/session-context';
import { useUnitsStore } from '@entities/app-settings/units-context';

import styles from './WeatherHeader.module.scss';
import type { WeatherWidgetSettings } from '../settings-schema';
import { weatherIconFor } from '../weather-icons';

const ICON_SIZE_PX = 20;

export const WeatherHeader = observer(() => {
  const units = useUnitsStore();

  const settings = useWidgetSettings<WeatherWidgetSettings>('weather');
  const { showAirTemp, showCompass, showConditions } = settings;

  const { sessionInfo } = useSessionStore();
  const { environment } = useEnvironmentStore();

  const { unitSystem } = units;
  const tUnit = tempUnit(unitSystem);

  const airTempC =
    environment?.airTemp ?? parseWeekendFloat(sessionInfo?.trackAirTemp);
  const skies = environment?.skies;
  const visibleAirTemp = showAirTemp ? airTempC : null;
  const WeatherIcon = weatherIconFor(skies, environment?.trackWetness);

  if (!showConditions && visibleAirTemp == null) {
    return null;
  }

  return (
    <div className={`${styles.header} ${showCompass ? styles.hasCompass : ''}`}>
      {showConditions && (
        <div className={styles.conditionSection}>
          <div className={styles.iconWrapper}>
            <WeatherIcon size={ICON_SIZE_PX} className={styles.icon} />
          </div>
          <span className={styles.conditionText}>{getSkiesLabel(skies)}</span>
        </div>
      )}

      {visibleAirTemp != null && (
        <span className={styles.airTempValue}>
          {Math.round(convertTemp(visibleAirTemp, unitSystem))}
          <span className={styles.unit}>{tUnit}</span>
        </span>
      )}
    </div>
  );
});
