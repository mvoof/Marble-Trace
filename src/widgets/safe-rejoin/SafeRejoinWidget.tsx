import { observer } from 'mobx-react-lite';
import { useWidgetSettings } from '@entities/layout/useWidgetSettings';
import { cx } from '@shared/lib/class-names';
import { FixedDigits } from '@shared/ui/FixedDigits/FixedDigits';
import { WidgetPanel } from '@shared/ui/WidgetPanel/WidgetPanel';
import { useSafeRejoinStore } from './safe-rejoin.store';
import type { SafeRejoinWidgetSettings } from './settings-schema';
import styles from './SafeRejoinWidget.module.scss';

const RejoinTimer = observer(() => {
  const { timerText } = useSafeRejoinStore();

  return <FixedDigits className={styles.timer} text={timerText} />;
});

const RejoinGroup = observer(() => {
  const { groupText } = useSafeRejoinStore();

  return groupText ? (
    <FixedDigits className={styles.group} text={groupText} />
  ) : null;
});

export const SafeRejoinWidget = observer(() => {
  const { status } = useSafeRejoinStore();
  const { showTimer } =
    useWidgetSettings<SafeRejoinWidgetSettings>('safe-rejoin');
  const clear = status === 'clear';

  return (
    <WidgetPanel
      direction="row"
      gap={0}
      minWidth={0}
      className={cx(styles.root, clear && styles.clear)}
    >
      <span className={cx(styles.badge, !showTimer && styles.badgeAlone)}>
        {clear ? 'CLEAR' : 'HOLD'}
        {showTimer && !clear && <RejoinGroup />}
      </span>
      {showTimer && <RejoinTimer />}
    </WidgetPanel>
  );
});
