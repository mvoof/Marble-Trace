import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Button } from 'antd';
import { useBindingsStore } from './bindings-context';
import { BindingSummaryRow } from './BindingSummaryRow';
import { BindingCaptureModal } from './BindingCaptureModal';
import styles from './WidgetBindingsSummary.module.scss';

interface WidgetBindingsSummaryProps {
  widgetType: string;
  /** Opens the Hotkeys page filtered to this widget. */
  onOpenHotkeys: () => void;
}

/**
 * A widget type's bindings. They belong to the widget, not to the copy being
 * edited, so every copy shows and edits the same ones.
 */
export const WidgetBindingsSummary = observer(
  ({ widgetType, onOpenHotkeys }: WidgetBindingsSummaryProps) => {
    const bindings = useBindingsStore();
    const { t } = useTranslation('main-app');

    const rows = bindings.widgetBindings(widgetType);

    return (
      <>
        <div className={styles.root}>
          <div className={styles.header}>
            <span className={styles.shared}>
              {t('widgetSettings.hotkeysShared')}
            </span>

            <Button size="small" onClick={onOpenHotkeys}>
              {t('widgetSettings.hotkeysChange')}
            </Button>
          </div>

          {rows.map(({ action }) => (
            <BindingSummaryRow key={action.id} action={action} />
          ))}
        </div>
        <BindingCaptureModal />
      </>
    );
  }
);
