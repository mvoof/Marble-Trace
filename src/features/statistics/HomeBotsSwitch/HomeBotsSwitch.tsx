import { Button, Switch, Tooltip } from 'antd';
import { Bot } from 'lucide-react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';

import { useStatisticsStore } from '../statistics-context';

const BOT_ICON_SIZE = 13;

export const HomeBotsSwitch = observer(
  ({ compact = false }: { compact?: boolean }) => {
    const { t } = useTranslation('main-app');
    const statistics = useStatisticsStore();
    const label = t('homePage.statsWithBots');

    const handleChange = (withBots: boolean) =>
      void statistics.setHomeWithBots(withBots);

    const handleToggle = () => handleChange(!statistics.homeWithBots);

    if (compact) {
      return (
        <Tooltip title={label} trigger={['hover', 'focus']}>
          <Button
            size="small"
            type={statistics.homeWithBots ? 'primary' : 'default'}
            icon={<Bot size={BOT_ICON_SIZE} aria-hidden />}
            aria-label={label}
            aria-pressed={statistics.homeWithBots}
            onClick={handleToggle}
          />
        </Tooltip>
      );
    }

    return (
      <Switch
        aria-label={label}
        size="small"
        checked={statistics.homeWithBots}
        onChange={handleChange}
      />
    );
  }
);
