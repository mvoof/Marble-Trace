import { useEffect, useRef, type PointerEvent } from 'react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';

import { RemoteCanvas } from './RemoteCanvas';
import { RemoteStatusOverlay } from './RemoteStatusOverlay';
import { RemoteFullscreenButton } from './RemoteFullscreenButton';
import styles from './RemoteWindow.module.scss';
import { useRemoteScreenStore } from '@features/remote-screens/remote-screen-context';
import { useLayoutToastStore } from '@entities/layout/layout-toast-context';
import { ScreenToast, ScreenToastStack } from '@app/windows/ScreenToast';

const SWIPE_DISTANCE_PX = 48;
const SWIPE_HORIZONTAL_RATIO = 1.5;

interface PageSwipeStart {
  pointerId: number;
  clientX: number;
  clientY: number;
}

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
  const swipeStart = useRef<PageSwipeStart | null>(null);
  const pages = screen.snapshot?.monitor.pages ?? [];
  const canSwipe =
    screen.snapshot?.monitor.swipePages === true &&
    screen.connection === 'connected' &&
    pages.length > 1;
  const activeIndex = pages.findIndex(
    (page) => page.id === screen.snapshot?.activePageId
  );
  const activePageName =
    pages[activeIndex]?.name ||
    t('layoutEditor.screenPages.number', {
      number: Math.max(0, activeIndex) + 1,
    });
  const activePageLabel = screen.snapshot?.pagingSelected
    ? `${screen.snapshot.monitor.name} · ${activePageName}`
    : activePageName;

  const startSwipe = (event: PointerEvent<HTMLDivElement>) => {
    if (event.pointerType !== 'touch') {
      return;
    }

    swipeStart.current = null;

    if (
      !event.isPrimary ||
      (event.target instanceof Element &&
        event.target.closest('button, a, input, select, textarea'))
    ) {
      return;
    }

    swipeStart.current = {
      pointerId: event.pointerId,
      clientX: event.clientX,
      clientY: event.clientY,
    };
  };

  const finishSwipe = (event: PointerEvent<HTMLDivElement>) => {
    const start = swipeStart.current;

    if (start?.pointerId !== event.pointerId) {
      return;
    }

    swipeStart.current = null;
    const horizontal = event.clientX - start.clientX;
    const vertical = event.clientY - start.clientY;

    if (
      Math.abs(horizontal) >= SWIPE_DISTANCE_PX &&
      Math.abs(horizontal) >= Math.abs(vertical) * SWIPE_HORIZONTAL_RATIO
    ) {
      screen.sendPageStep?.(horizontal < 0 ? 1 : -1);
    }
  };

  const cancelSwipe = () => {
    swipeStart.current = null;
  };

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
    <div
      className={styles.window}
      style={{ background: screen.background }}
      onPointerDown={canSwipe ? startSwipe : undefined}
      onPointerUp={canSwipe ? finishSwipe : undefined}
      onPointerCancel={cancelSwipe}
    >
      {screen.isReady && <RemoteCanvas />}

      <RemoteStatusOverlay />

      {screen.isReady && <RemoteFullscreenButton />}
      {screen.isReady &&
        screen.snapshot &&
        (layoutToast.isPageNavigationUnavailable ||
          layoutToast.pageId !== null) && (
          <ScreenToastStack>
            <ScreenToast variant="page">
              {layoutToast.isPageNavigationUnavailable
                ? t('layoutEditor.screenPages.navigationUnavailable')
                : activePageLabel}
            </ScreenToast>
          </ScreenToastStack>
        )}
    </div>
  );
});
