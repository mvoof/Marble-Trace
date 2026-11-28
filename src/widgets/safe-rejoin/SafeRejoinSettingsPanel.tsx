import { observer } from 'mobx-react-lite';
import { Card } from '@features/widget-settings/Card';
import { schemaRows } from '@features/widget-settings/schema-rows';
import styles from '@features/widget-settings/WidgetSettings.module.scss';
import { SAFE_REJOIN_SETTINGS } from './settings-schema';

export const PANEL_WIDGET_IDS = ['safe-rejoin'];

const { Row } = schemaRows(SAFE_REJOIN_SETTINGS);

export const SafeRejoinSettingsPanel = observer(() => (
  <Card group="behaviour">
    <div className={styles.fieldGroup}>
      <Row setting="minimumGapS" />
    </div>
    <div className={styles.fieldGroup}>
      <Row setting="showTimer" />
    </div>
  </Card>
));
