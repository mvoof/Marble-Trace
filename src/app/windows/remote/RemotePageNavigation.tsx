import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { ChevronLeft, ChevronRight } from 'lucide-react';

import { useRemoteScreenStore } from '@features/remote-screens/remote-screen-context';

import styles from './RemoteFullscreenButton.module.scss';

export const RemotePageNavigation = observer(
  ({ iconSize }: { iconSize: number }) => {
    const screen = useRemoteScreenStore();
    const { t } = useTranslation('main-app');
    const canPage =
      screen.connection === 'connected' &&
      !!screen.sendPageStep &&
      screen.snapshot?.monitor.showPageButtons !== false &&
      (screen.snapshot?.monitor.pages?.length ?? 0) > 1;
    const previousPage = t('bindings.actions.previousPage');
    const nextPage = t('bindings.actions.nextPage');

    if (!canPage) {
      return null;
    }

    return (
      <nav
        className={styles.pageNavigation}
        aria-label={t('layoutEditor.screenPages.active')}
      >
        <button
          type="button"
          className={styles.button}
          aria-label={previousPage}
          title={previousPage}
          onClick={() => screen.sendPageStep?.(-1)}
        >
          <ChevronLeft size={iconSize} aria-hidden />
        </button>
        <button
          type="button"
          className={styles.button}
          aria-label={nextPage}
          title={nextPage}
          onClick={() => screen.sendPageStep?.(1)}
        >
          <ChevronRight size={iconSize} aria-hidden />
        </button>
      </nav>
    );
  }
);
