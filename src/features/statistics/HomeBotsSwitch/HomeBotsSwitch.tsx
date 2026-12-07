import { Switch } from 'antd';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';

import { useStatisticsStore } from '../statistics-context';
import styles from './HomeBotsSwitch.module.scss';

export const HomeBotsSwitch = observer(() => {
  const { t } = useTranslation('main-app');
  const statistics = useStatisticsStore();

  const handleChange = (withBots: boolean) =>
    void statistics.setHomeWithBots(withBots);

  return (
    <label className={styles.control}>
      <Switch
        size="small"
        checked={statistics.homeWithBots}
        onChange={handleChange}
      />
      {t('homePage.statsWithBots')}
    </label>
  );
});
