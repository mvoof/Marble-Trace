import { useEffect } from 'react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { ChevronLeft, ChevronRight } from 'lucide-react';

import { RemoteCanvas } from './RemoteCanvas';
import { RemoteStatusOverlay } from './RemoteStatusOverlay';
import { RemoteFullscreenButton } from './RemoteFullscreenButton';
import styles from './RemoteWindow.module.scss';
import { useRemoteScreenStore } from '@features/remote-screens/remote-screen-context';
import { useLayoutToastStore } from '@entities/layout/layout-toast-context';
import { ScreenToast, ScreenToastStack } from '@app/windows/ScreenToast';

/**
 * Shell of a remote screen: the browser-side counterpart of `OverlayWindow`.
 *
 * It owns exactly one browser concern — how much room the page actually has.
 * `visualViewport` rather than `innerHeight`: on a phone the address bar takes
 * a slice of the screen and hands it back on scroll, and a layout sized to the
 * wrong number is either clipped or floating in a gap.
 */
export const RemoteWindow = observer(() => {
  const screen = useRemoteScreenStore();
  const layoutToast = useLayoutToastStore();
  const { t } = useTranslation('main-app');
  const pages = screen.snapshot?.monitor.pages ?? [];
  const activeIndex = pages.findIndex(
    (page) => page.id === screen.snapshot?.activePageId
  );
  const activePageName =
    pages[activeIndex]?.name ||
    t('layoutEditor.screenPages.number', {
      number: Math.max(0, activeIndex) + 1,
    });

  useEffect(() => {
    const measure = () => {
      const viewport = window.visualViewport;

      screen.setViewport(
        Math.round(viewport?.width ?? window.innerWidth),
        Math.round(viewport?.height ?? window.innerHeight)
      );
    };

    measure();

    const viewport = window.visualViewport;

    viewport?.addEventListener('resize', measure);
    window.addEventListener('resize', measure);
    window.addEventListener('orientationchange', measure);

    return () => {
      viewport?.removeEventListener('resize', measure);
      window.removeEventListener('resize', measure);
      window.removeEventListener('orientationchange', measure);
    };
  }, [screen]);

  return (
    // Data-driven on purpose: the ground is a per-screen colour the user picks,
    // which no class can carry.
    <div className={styles.window} style={{ background: screen.background }}>
      {screen.isReady && <RemoteCanvas />}

      <RemoteStatusOverlay />

      {screen.isReady && <RemoteFullscreenButton />}
      {screen.isReady && screen.snapshot && layoutToast.pageId !== null && (
        <ScreenToastStack>
          <ScreenToast>
            {screen.snapshot.pagingSelected &&
              `${screen.snapshot.monitor.name} · `}
            {activePageName}
          </ScreenToast>
        </ScreenToastStack>
      )}
      {pages.length > 1 && (
        <nav
          className={styles.pageNavigation}
          aria-label={t('layoutEditor.screenPages.active', {
            defaultValue: 'Active page',
          })}
        >
          <button
            type="button"
            aria-label={t('bindings.actions.previousPage')}
            disabled={screen.connection !== 'connected'}
            onClick={() => screen.sendPageStep?.(-1)}
          >
            <ChevronLeft size={20} />
          </button>
          <span>{activePageName}</span>
          <button
            type="button"
            aria-label={t('bindings.actions.nextPage')}
            disabled={screen.connection !== 'connected'}
            onClick={() => screen.sendPageStep?.(1)}
          >
            <ChevronRight size={20} />
          </button>
        </nav>
      )}
    </div>
  );
});
