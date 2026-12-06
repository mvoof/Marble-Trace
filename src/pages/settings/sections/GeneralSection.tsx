import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Segmented, Select, Switch } from 'antd';
import type { UnitSystem } from '@shared/contracts/domain';
import type { AppLanguage } from '@shared/contracts/domain';
import { useAppSettingsStore } from '@entities/app-settings/app-settings-context';
import { useUnitsStore } from '@entities/app-settings/units-context';
import { useHeaderAppearanceStore } from '@features/header-appearance/header-appearance-context';
import {
  HOLIDAY_LIGHT_MODES,
  type HolidayLightMode,
} from '@features/header-appearance/header-appearance.store';
import { SettingsCard } from '@shared/ui/SettingsCard/SettingsCard';
import styles from '../SettingsPage.module.scss';

export const GeneralSection = observer(() => {
  const appSettings = useAppSettingsStore();
  const units = useUnitsStore();
  const appearance = useHeaderAppearanceStore();
  const { t } = useTranslation('main-app');
  const { holidayOptions, updateHolidayOptions } = appearance;

  const languageOptions: { value: AppLanguage; label: string }[] = [
    { value: 'system', label: t('settingsPage.language.system') },
    { value: 'en', label: 'English' },
    { value: 'es', label: 'Español' },
    { value: 'ru', label: 'Русский' },
    { value: 'zh', label: '中文' },
    { value: 'de', label: 'Deutsch' },
    { value: 'fr', label: 'Français' },
    { value: 'pt-BR', label: 'Português (Brasil)' },
  ];

  return (
    <>
      <SettingsCard title={t('settingsPage.language.title')}>
        <div className={styles.fieldGroup}>
          <span className={styles.fieldLabel}>
            {t('settingsPage.language.fieldLabel')}
          </span>

          <Select
            className={styles.selectWidth}
            value={appSettings.appSettings.language}
            onChange={(value: AppLanguage) => appSettings.setLanguage(value)}
            options={languageOptions}
          />
        </div>
      </SettingsCard>

      <SettingsCard title={t('settingsPage.systemUnits.title')}>
        <div className={styles.fieldGroup}>
          <span className={styles.fieldLabel}>
            {t('settingsPage.systemUnits.fieldLabel')}
          </span>

          <Segmented
            block
            options={[
              { label: t('settingsPage.systemUnits.metric'), value: 'metric' },
              {
                label: t('settingsPage.systemUnits.imperial'),
                value: 'imperial',
              },
            ]}
            value={units.unitSystem}
            onChange={(value) => units.setSystem(value as UnitSystem)}
          />
        </div>
      </SettingsCard>

      <SettingsCard title={t('settingsPage.startupBehavior.title')}>
        <div className={styles.fieldGroup}>
          <div className={styles.fieldRow}>
            <div className={styles.fieldTexts}>
              <div className={styles.fieldTitle}>
                {t('settingsPage.startupBehavior.launchMinimizedTitle')}
              </div>

              <div className={styles.fieldDesc}>
                {t('settingsPage.startupBehavior.launchMinimizedDesc')}
              </div>
            </div>

            <Switch
              checked={appSettings.appSettings.startMinimized}
              onChange={(v) => appSettings.update({ startMinimized: v })}
            />
          </div>
        </div>
      </SettingsCard>

      <SettingsCard title={t('settingsPage.appearance.title')}>
        <div className={styles.fieldGroup}>
          <div className={styles.fieldRow}>
            <div className={styles.fieldTexts}>
              <div className={styles.fieldTitle}>
                {t('settingsPage.appearance.headerAnimationTitle')}
              </div>

              <div className={styles.fieldDesc}>
                {t('settingsPage.appearance.headerAnimationDesc')}
              </div>
            </div>

            <Switch
              checked={appSettings.appSettings.headerAnimation}
              onChange={(isOn) => appSettings.update({ headerAnimation: isOn })}
            />
          </div>
          <div className={styles.fieldRow}>
            <div className={styles.fieldTexts}>
              <div id="seasonal-animation-title" className={styles.fieldTitle}>
                {t('settingsPage.appearance.seasonalAnimationTitle')}
              </div>

              <div id="seasonal-animation-desc" className={styles.fieldDesc}>
                {t('settingsPage.appearance.seasonalAnimationDesc')}
              </div>
            </div>

            <Switch
              aria-labelledby="seasonal-animation-title"
              aria-describedby="seasonal-animation-desc"
              checked={appearance.seasonalAnimationEnabled}
              onChange={appearance.setSeasonalAnimation}
            />
          </div>
        </div>
      </SettingsCard>

      <SettingsCard title={t('settingsPage.holiday.title')}>
        <div className={styles.fieldGroup}>
          <div className={styles.fieldRow}>
            <span id="holiday-light-mode" className={styles.fieldTitle}>
              {t('settingsPage.holiday.lightMode')}
            </span>
            <Select
              aria-labelledby="holiday-light-mode"
              className={styles.selectWidth}
              value={holidayOptions.lightMode}
              options={HOLIDAY_LIGHT_MODES.map((mode) => ({
                value: mode,
                label: t(`settingsPage.holiday.modes.${mode}`),
              }))}
              onChange={(lightMode: HolidayLightMode) =>
                updateHolidayOptions({ lightMode })
              }
            />
          </div>

          <div className={styles.fieldRow}>
            <span id="holiday-decoration-style" className={styles.fieldTitle}>
              {t('settingsPage.holiday.decorations')}
            </span>
            <Segmented
              aria-labelledby="holiday-decoration-style"
              value={holidayOptions.ornaments ? 'ornaments' : 'lights'}
              options={[
                {
                  label: t('settingsPage.holiday.ornaments'),
                  value: 'ornaments',
                },
                { label: t('settingsPage.holiday.lights'), value: 'lights' },
              ]}
              onChange={(style) =>
                updateHolidayOptions({ ornaments: style === 'ornaments' })
              }
            />
          </div>

          <div className={styles.fieldRow}>
            <span id="holiday-placement" className={styles.fieldTitle}>
              {t('settingsPage.holiday.placement')}
            </span>
            <Segmented
              aria-labelledby="holiday-placement"
              value={holidayOptions.edgesOnly ? 'edges' : 'full'}
              options={[
                { label: t('settingsPage.holiday.fullWidth'), value: 'full' },
                { label: t('settingsPage.holiday.edges'), value: 'edges' },
              ]}
              onChange={(placement) =>
                updateHolidayOptions({ edgesOnly: placement === 'edges' })
              }
            />
          </div>

          {(['coloredLights', 'snow', 'cursorTrail'] as const).map((option) => (
            <div key={option} className={styles.fieldRow}>
              <span id={`holiday-${option}`} className={styles.fieldTitle}>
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
        </div>
      </SettingsCard>
    </>
  );
});
