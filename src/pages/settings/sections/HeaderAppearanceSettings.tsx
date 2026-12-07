import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Segmented, Select, Switch } from 'antd';
import { useAppSettingsStore } from '@entities/app-settings/app-settings-context';
import { useHeaderAppearanceStore } from '@features/header-appearance/header-appearance-context';
import {
  HEADER_ANIMATION_MODES,
  HOLIDAY_LIGHT_MODES,
  type HolidayLightMode,
} from '@entities/app-settings/header-appearance-preferences';
import { SettingsCard } from '@shared/ui/SettingsCard/SettingsCard';
import styles from './HeaderAppearanceSettings.module.scss';

export const HeaderAppearanceSettings = observer(() => {
  const appSettings = useAppSettingsStore();
  const appearance = useHeaderAppearanceStore();
  const { t } = useTranslation('main-app');
  const { animation, mode, holidayOptions, updateHolidayOptions } = appearance;

  return (
    <SettingsCard title={t('settingsPage.appearance.title')} wide>
      <div className={styles.controls}>
        <div className={styles.row}>
          <span id="header-animation-label" className={styles.label}>
            {t('settingsPage.appearance.headerAnimationTitle')}
          </span>
          <Switch
            aria-labelledby="header-animation-label"
            checked={animation !== 'off'}
            onChange={(headerAnimation) =>
              appSettings.update({ headerAnimation })
            }
          />
        </div>

        {animation !== 'off' && (
          <div className={styles.field}>
            <span id="header-animation-mode-label" className={styles.label}>
              {t('settingsPage.appearance.modeTitle')}
            </span>
            <Segmented
              className={styles.segmented}
              aria-labelledby="header-animation-mode-label"
              aria-describedby={
                mode === 'auto'
                  ? 'header-animation-auto-description'
                  : undefined
              }
              value={mode}
              options={HEADER_ANIMATION_MODES.map((value) => ({
                value,
                label: t(`settingsPage.appearance.modes.${value}`),
              }))}
              onChange={appearance.setMode}
            />
            {mode === 'auto' && (
              <span
                id="header-animation-auto-description"
                className={styles.description}
              >
                {t('settingsPage.appearance.autoDescription')}
              </span>
            )}
          </div>
        )}

        {animation === 'holiday' && (
          <div className={styles.holidayOptions}>
            <section
              className={styles.group}
              aria-labelledby="holiday-design-title"
            >
              <h4 id="holiday-design-title" className={styles.groupTitle}>
                {t('settingsPage.holiday.designTitle')}
              </h4>
              <div className={styles.field}>
                <span id="holiday-decoration-style" className={styles.label}>
                  {t('settingsPage.holiday.decorations')}
                </span>
                <Segmented
                  className={styles.segmented}
                  aria-labelledby="holiday-decoration-style"
                  value={holidayOptions.ornaments ? 'ornaments' : 'lights'}
                  options={[
                    {
                      label: t('settingsPage.holiday.ornaments'),
                      value: 'ornaments',
                    },
                    {
                      label: t('settingsPage.holiday.lights'),
                      value: 'lights',
                    },
                  ]}
                  onChange={(style) =>
                    updateHolidayOptions({ ornaments: style === 'ornaments' })
                  }
                />
              </div>
              <div className={styles.field}>
                <span id="holiday-placement" className={styles.label}>
                  {t('settingsPage.holiday.placement')}
                </span>
                <Segmented
                  className={styles.segmented}
                  aria-labelledby="holiday-placement"
                  value={holidayOptions.edgesOnly ? 'edges' : 'full'}
                  options={[
                    {
                      label: t('settingsPage.holiday.fullWidth'),
                      value: 'full',
                    },
                    { label: t('settingsPage.holiday.edges'), value: 'edges' },
                  ]}
                  onChange={(placement) =>
                    updateHolidayOptions({ edgesOnly: placement === 'edges' })
                  }
                />
              </div>
            </section>

            <section
              className={styles.group}
              aria-labelledby="holiday-lights-title"
            >
              <h4 id="holiday-lights-title" className={styles.groupTitle}>
                {t('settingsPage.holiday.lightsTitle')}
              </h4>
              <div className={styles.field}>
                <span id="holiday-light-mode" className={styles.label}>
                  {t('settingsPage.holiday.lightMode')}
                </span>
                <Select
                  aria-labelledby="holiday-light-mode"
                  value={holidayOptions.lightMode}
                  options={HOLIDAY_LIGHT_MODES.map((value) => ({
                    value,
                    label: t(`settingsPage.holiday.modes.${value}`),
                  }))}
                  onChange={(lightMode: HolidayLightMode) =>
                    updateHolidayOptions({ lightMode })
                  }
                />
              </div>
              <div className={styles.row}>
                <span id="holiday-coloredLights" className={styles.label}>
                  {t('settingsPage.holiday.coloredLights')}
                </span>
                <Switch
                  aria-labelledby="holiday-coloredLights"
                  checked={holidayOptions.coloredLights}
                  onChange={(coloredLights) =>
                    updateHolidayOptions({ coloredLights })
                  }
                />
              </div>
            </section>

            <section
              className={styles.group}
              aria-labelledby="holiday-effects-title"
            >
              <h4 id="holiday-effects-title" className={styles.groupTitle}>
                {t('settingsPage.holiday.effectsTitle')}
              </h4>
              {(['snow', 'cursorTrail'] as const).map((option) => (
                <div key={option} className={styles.row}>
                  <span id={`holiday-${option}`} className={styles.label}>
                    {t(`settingsPage.holiday.${option}`)}
                  </span>
                  <Switch
                    aria-labelledby={`holiday-${option}`}
                    checked={holidayOptions[option]}
                    onChange={(enabled) =>
                      updateHolidayOptions({ [option]: enabled })
                    }
                  />
                </div>
              ))}
            </section>
          </div>
        )}
      </div>
    </SettingsCard>
  );
});
