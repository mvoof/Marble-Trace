import type { ReactNode } from 'react';
import { observer } from 'mobx-react-lite';
import { Layers, MousePointer2 } from 'lucide-react';

import { cx } from '@shared/lib/class-names';
import styles from './ScreenToast.module.scss';

const ICON_SIZE = 14;

export const ScreenToastStack = observer(
  ({ children }: { children: ReactNode }) => (
    <div className={styles.stack}>{children}</div>
  )
);

export const ScreenToast = observer(
  ({
    children,
    interact = false,
  }: {
    children: ReactNode;
    interact?: boolean;
  }) => {
    const Icon = interact ? MousePointer2 : Layers;

    return (
      <output className={cx(styles.toast, interact && styles.interact)}>
        <Icon size={ICON_SIZE} className={styles.icon} />
        <span className={styles.text}>{children}</span>
      </output>
    );
  }
);
