import type { ReactNode } from 'react';
import { observer } from 'mobx-react-lite';

import styles from './InspectorHeader.module.scss';

export const InspectorHeader = observer(
  ({ title, children }: { title: string; children?: ReactNode }) => (
    <header className={styles.header}>
      <span className={styles.name}>{title}</span>
      {children}
    </header>
  )
);
