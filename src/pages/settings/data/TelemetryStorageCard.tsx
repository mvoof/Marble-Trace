import { useEffect, useMemo, useState } from 'react';
import { App, Button, DatePicker, Flex } from 'antd';
import dayjs, { type Dayjs } from 'dayjs';
import { CalendarDays } from 'lucide-react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';

import { useLapAnalysisStore } from '@features/lap-analysis/lap-analysis-context';
import { useStatisticsStore } from '@features/statistics/statistics-context';
import { SettingsCard } from '@shared/ui/SettingsCard/SettingsCard';
import styles from './DataPage.module.scss';

const BYTES_PER_MEBIBYTE = 1024 ** 2;
const DAYS_TO_KEEP = 7;
const CALENDAR_ICON_SIZE = 14;

const earliestCutoff = (endedAt: number | null) =>
  endedAt === null
    ? undefined
    : dayjs.unix(endedAt).startOf('day').add(1, 'day');

const initialCutoff = (minimum: Dayjs | undefined) => {
  const cutoff = dayjs().startOf('day').subtract(DAYS_TO_KEEP, 'day');

  return minimum && !cutoff.isBefore(minimum) ? cutoff : null;
};

type StorageAction = 'clearDatabase' | 'deleteFiles';

export const TelemetryStorageCard = observer(() => {
  const { t, i18n } = useTranslation('main-app');
  const { message, modal } = App.useApp();
  const statistics = useStatisticsStore();
  const analysis = useLapAnalysisStore();
  const [size, setSize] = useState<number>();
  const [databaseDate, setDatabaseDate] = useState<Dayjs | null>();
  const [filesDate, setFilesDate] = useState<Dayjs | null>();
  const [minimumDatabaseDate, setMinimumDatabaseDate] = useState<Dayjs>();
  const [minimumFilesDate, setMinimumFilesDate] = useState<Dayjs>();
  const [refreshVersion, setRefreshVersion] = useState(0);
  const folderPath = statistics.folder?.path;
  const [pending, setPending] = useState<StorageAction>();

  useEffect(() => {
    let active = true;

    void statistics
      .databaseSize()
      .then((bytes) => {
        if (active) {
          setSize(bytes);
        }
      })
      .catch(() => undefined);

    void statistics
      .storageDateBounds()
      .then(([oldestAnalysis, oldestFile]) => {
        if (active) {
          setMinimumDatabaseDate(earliestCutoff(oldestAnalysis));
          setMinimumFilesDate(earliestCutoff(oldestFile));
        }
      })
      .catch(() => {
        if (active) {
          setMinimumDatabaseDate(undefined);
          setMinimumFilesDate(undefined);
        }
      });

    return () => {
      active = false;
    };
  }, [statistics, statistics.importStatus.phase, folderPath, refreshVersion]);

  const confirm = (action: StorageAction, cutoff: Dayjs | null) => {
    if (cutoff === null) {
      return;
    }

    const before = cutoff.startOf('day').unix();
    const date = cutoff.format('YYYY-MM-DD');

    modal.confirm({
      title: t(`dataPage.telemetryStorage.${action}`),
      content: t(`dataPage.telemetryStorage.${action}Confirm`, { date }),
      okText: t(`dataPage.telemetryStorage.${action}`),
      okButtonProps: { danger: true },
      onOk: async () => {
        setPending(action);

        try {
          if (action === 'clearDatabase') {
            const bytes = await statistics
              .clearAnalysisBefore(before)
              .finally(async () => {
                await analysis.load();
                await analysis.syncTelemetry();
              });
            setSize(bytes);
            message.success(t('dataPage.telemetryStorage.databaseCleared'));
          } else {
            const count = await statistics.deleteFilesBefore(before);
            message.success(
              t('dataPage.telemetryStorage.filesDeleted', { count })
            );
          }
        } catch (error) {
          message.error(String(error));
        } finally {
          setRefreshVersion((version) => version + 1);
          setPending(undefined);
        }
      },
    });
  };

  const disabled =
    pending !== undefined || statistics.importStatus.phase === 'reading';
  const databaseCutoff =
    databaseDate === undefined
      ? initialCutoff(minimumDatabaseDate)
      : databaseDate;
  const filesCutoff =
    filesDate === undefined ? initialCutoff(minimumFilesDate) : filesDate;
  const validDatabaseCutoff =
    minimumDatabaseDate &&
    databaseCutoff &&
    !databaseCutoff.isBefore(minimumDatabaseDate, 'day');
  const validFilesCutoff =
    minimumFilesDate &&
    filesCutoff &&
    !filesCutoff.isBefore(minimumFilesDate, 'day');
  const dateLabel = t('dataPage.telemetryStorage.beforeDate');
  const sizeFormatter = useMemo(
    () => new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 }),
    [i18n.language]
  );
  const formattedSize =
    size === undefined ? '—' : sizeFormatter.format(size / BYTES_PER_MEBIBYTE);

  return (
    <SettingsCard title={t('dataPage.telemetryStorage.title')}>
      <div className={styles.fieldGroup}>
        <div className={styles.fieldRow}>
          <div className={styles.fieldTexts}>
            <div className={styles.fieldTitle}>
              {t('dataPage.telemetryStorage.databaseSize', {
                size: formattedSize,
              })}
            </div>
            <div className={styles.fieldDesc}>
              {t('dataPage.telemetryStorage.clearDatabaseDesc')}
            </div>
          </div>
          <Flex gap={8} align="center">
            <DatePicker
              size="small"
              aria-label={dateLabel}
              minDate={minimumDatabaseDate}
              disabled={disabled || minimumDatabaseDate === undefined}
              suffixIcon={
                <CalendarDays
                  size={CALENDAR_ICON_SIZE}
                  className={styles.datePickerIcon}
                />
              }
              value={validDatabaseCutoff ? databaseCutoff : null}
              onChange={setDatabaseDate}
            />
            <Button
              danger
              size="small"
              loading={pending === 'clearDatabase'}
              disabled={disabled || !validDatabaseCutoff}
              onClick={() => confirm('clearDatabase', databaseCutoff)}
            >
              {t('dataPage.telemetryStorage.clearDatabase')}
            </Button>
          </Flex>
        </div>
      </div>
      <div className={styles.fieldGroup}>
        <div className={styles.fieldRow}>
          <div className={styles.fieldTexts}>
            <div className={styles.fieldTitle}>
              {t('dataPage.telemetryStorage.filesTitle')}
            </div>
            <div className={styles.fieldDesc}>
              {t('dataPage.telemetryStorage.deleteFilesDesc')}
            </div>
          </div>
          <Flex gap={8} align="center">
            <DatePicker
              size="small"
              aria-label={dateLabel}
              minDate={minimumFilesDate}
              disabled={disabled || minimumFilesDate === undefined}
              suffixIcon={
                <CalendarDays
                  size={CALENDAR_ICON_SIZE}
                  className={styles.datePickerIcon}
                />
              }
              value={validFilesCutoff ? filesCutoff : null}
              onChange={setFilesDate}
            />
            <Button
              danger
              size="small"
              loading={pending === 'deleteFiles'}
              disabled={disabled || !validFilesCutoff}
              onClick={() => confirm('deleteFiles', filesCutoff)}
            >
              {t('dataPage.telemetryStorage.deleteFiles')}
            </Button>
          </Flex>
        </div>
      </div>
    </SettingsCard>
  );
});
