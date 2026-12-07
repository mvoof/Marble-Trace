import { Switch, Tooltip } from 'antd';
import { Bot } from 'lucide-react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';

import { useStatisticsStore } from '../statistics-context';
import styles from './HomeBotsSwitch.module.scss';

const BOT_ICON_SIZE = 13;

export const HomeBotsSwitch = observer(
  ({ compact = false }: { compact?: boolean }) => {
    const { t } = useTranslation('main-app');
    const statistics = useStatisticsStore();
    const label = t('homePage.statsWithBots');

    const handleChange = (withBots: boolean) =>
      void statistics.setHomeWithBots(withBots);

    const icon = compact ? (
      <Bot size={BOT_ICON_SIZE} className={styles.icon} aria-hidden />
    ) : undefined;
    const control = (
      <Switch
        aria-label={compact ? label : undefined}
        size={compact ? 'default' : 'small'}
        checked={statistics.homeWithBots}
        checkedChildren={icon}
        unCheckedChildren={icon}
        onChange={handleChange}
      />
    );

    return compact ? (
      <Tooltip title={label} trigger={['hover', 'focus']}>
        {control}
      </Tooltip>
    ) : (
      control
    );
  }
);
