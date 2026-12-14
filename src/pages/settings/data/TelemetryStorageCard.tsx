import { useEffect, useState } from 'react';
import { App, Button, Flex, Input } from 'antd';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';

import { useStatisticsStore } from '@features/statistics/statistics-context';
import { SettingsCard } from '@shared/ui/SettingsCard/SettingsCard';
import styles from './DataPage.module.scss';

const BYTES_PER_MEBIBYTE = 1024 ** 2;
const MILLISECONDS_PER_SECOND = 1000;

type StorageAction = 'clearDatabase' | 'deleteFiles';

export const TelemetryStorageCard = observer(() => {
  const { t, i18n } = useTranslation('main-app');
  const { message, modal } = App.useApp();
  const statistics = useStatisticsStore();
  const [size, setSize] = useState<number>();
  const [databaseDate, setDatabaseDate] = useState('');
  const [filesDate, setFilesDate] = useState('');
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

    return () => {
      active = false;
    };
  }, [statistics, statistics.importStatus.phase]);

  const confirm = (action: StorageAction, date: string) => {
    const before = Date.parse(date + 'T00:00:00') / MILLISECONDS_PER_SECOND;

    if (!Number.isFinite(before)) {
      return;
    }

    modal.confirm({
      title: t(`dataPage.telemetryStorage.${action}`),
      content: t(`dataPage.telemetryStorage.${action}Confirm`, { date }),
      okText: t(`dataPage.telemetryStorage.${action}`),
      okButtonProps: { danger: true },
      onOk: async () => {
        setPending(action);

        try {
          if (action === 'clearDatabase') {
            setSize(await statistics.clearAnalysisBefore(before));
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
          setPending(undefined);
        }
      },
    });
  };

  const disabled =
    pending !== undefined || statistics.importStatus.phase === 'reading';
  const dateLabel = t('dataPage.telemetryStorage.beforeDate');
  const formattedSize =
    size === undefined
      ? '—'
      : new Intl.NumberFormat(i18n.language, {
          maximumFractionDigits: 1,
        }).format(size / BYTES_PER_MEBIBYTE);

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
            <Input
              type="date"
              size="small"
              aria-label={dateLabel}
              value={databaseDate}
              onChange={(event) => setDatabaseDate(event.target.value)}
            />
            <Button
              danger
              size="small"
              loading={pending === 'clearDatabase'}
              disabled={disabled || !databaseDate}
              onClick={() => confirm('clearDatabase', databaseDate)}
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
            <Input
              type="date"
              size="small"
              aria-label={dateLabel}
              value={filesDate}
              onChange={(event) => setFilesDate(event.target.value)}
            />
            <Button
              danger
              size="small"
              loading={pending === 'deleteFiles'}
              disabled={
                disabled || !filesDate || statistics.folder?.path == null
              }
              onClick={() => confirm('deleteFiles', filesDate)}
            >
              {t('dataPage.telemetryStorage.deleteFiles')}
            </Button>
          </Flex>
        </div>
      </div>
    </SettingsCard>
  );
});
