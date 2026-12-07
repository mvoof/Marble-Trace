import { Segmented, Switch } from 'antd';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';

import { useStatisticsStore } from '../statistics-context';

export const HomeBotsSwitch = observer(
  ({ compact = false }: { compact?: boolean }) => {
    const { t } = useTranslation('main-app');
    const statistics = useStatisticsStore();
    const label = t('homePage.statsWithBots');

    const handleChange = (withBots: boolean) =>
      void statistics.setHomeWithBots(withBots);

    const handleBotFilterChange = (filter: 'withBots' | 'withoutBots') =>
      handleChange(filter === 'withBots');

    if (compact) {
      return (
        <Segmented
          aria-label={label}
          size="small"
          value={statistics.homeWithBots ? 'withBots' : 'withoutBots'}
          options={[
            { value: 'withBots', label: t('homePage.botFilter.withBots') },
            {
              value: 'withoutBots',
              label: t('homePage.botFilter.withoutBots'),
            },
          ]}
          onChange={handleBotFilterChange}
        />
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
