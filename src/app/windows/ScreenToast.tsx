import type { ReactNode } from 'react';
import { observer } from 'mobx-react-lite';
import { Layers, Monitor, MousePointer2 } from 'lucide-react';

import { cx } from '@shared/lib/class-names';
import styles from './ScreenToast.module.scss';

const ICON_SIZE = 14;
const TOAST_ICONS = {
  layout: Layers,
  page: Monitor,
  interact: MousePointer2,
};

export const ScreenToastStack = observer(
  ({ children }: { children: ReactNode }) => (
    <div className={styles.stack}>{children}</div>
  )
);

export const ScreenToast = observer(
  ({
    children,
    variant = 'layout',
  }: {
    children: ReactNode;
    variant?: keyof typeof TOAST_ICONS;
  }) => {
    const Icon = TOAST_ICONS[variant];

    return (
      <output
        className={cx(styles.toast, variant === 'interact' && styles.interact)}
      >
        <Icon size={ICON_SIZE} className={styles.icon} />
        <span className={styles.text}>{children}</span>
      </output>
    );
  }
);
