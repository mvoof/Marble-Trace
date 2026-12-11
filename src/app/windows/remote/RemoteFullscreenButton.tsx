import {
  useCallback,
  useEffect,
  useEffectEvent,
  useId,
  useRef,
  useState,
} from 'react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Maximize, Minimize } from 'lucide-react';

import { cx } from '@shared/lib/class-names';

import { getKeepAwakeStatus } from './keep-awake-status';
import { createKeepAwakeVideo } from './keep-awake-video';
import { RemotePageNavigation } from './RemotePageNavigation';
import styles from './RemoteFullscreenButton.module.scss';

const ICON_SIZE = 20;
const CONTROLS_VISIBLE_MS = 3000;

export const RemoteFullscreenButton = observer(() => {
  const { t } = useTranslation('main-app');
  const keepAwakeDescriptionId = useId();
  const [isFullscreen, setIsFullscreen] = useState(() =>
    Boolean(document.fullscreenElement)
  );
  const [hasError, setHasError] = useState(false);
  const [wakeLockFailed, setWakeLockFailed] = useState(false);
  const [keepAwake, setKeepAwake] = useState(false);
  const [wakeLockActive, setWakeLockActive] = useState(false);
  const [controlsVisible, setControlsVisible] = useState(false);
  const wakeLock = navigator.wakeLock;
  const canTryVideoFallback = !wakeLock && !window.isSecureContext;
  const videoFallback = useRef<ReturnType<typeof createKeepAwakeVideo> | null>(
    null
  );
  const hideTimer = useRef<number | undefined>(undefined);
  const revealControls = useCallback(() => {
    setControlsVisible(true);
    window.clearTimeout(hideTimer.current);
    hideTimer.current = window.setTimeout(
      () => setControlsVisible(false),
      CONTROLS_VISIBLE_MS
    );
  }, []);
  const reportWakeLockFailure = useEffectEvent(() => {
    setWakeLockActive(false);
    setWakeLockFailed(true);
    setKeepAwake(false);
    revealControls();
  });

  useEffect(() => {
    const revealOnMouseMove = (event: PointerEvent) => {
      if (event.pointerType === 'mouse') {
        revealControls();
      }
    };

    const updateFullscreen = () => {
      setIsFullscreen(Boolean(document.fullscreenElement));
      setControlsVisible(false);
    };

    const stopVideoWhenHidden = () => {
      if (!document.hidden || !videoFallback.current) {
        return;
      }

      const video = videoFallback.current;
      videoFallback.current = null;
      video.stop();
      setKeepAwake(false);
      setWakeLockActive(false);
    };

    document.addEventListener('click', revealControls, true);
    document.addEventListener('pointermove', revealOnMouseMove);
    document.addEventListener('fullscreenchange', updateFullscreen);
    document.addEventListener('visibilitychange', stopVideoWhenHidden);

    return () => {
      document.removeEventListener('click', revealControls, true);
      document.removeEventListener('pointermove', revealOnMouseMove);
      document.removeEventListener('fullscreenchange', updateFullscreen);
      document.removeEventListener('visibilitychange', stopVideoWhenHidden);
      window.clearTimeout(hideTimer.current);
      const video = videoFallback.current;
      videoFallback.current = null;
      video?.stop();
    };
  }, [revealControls]);

  useEffect(() => {
    if (!keepAwake || !wakeLock) {
      return;
    }

    let lock: WakeLockSentinel | undefined;
    let cancelled = false;
    let requesting = false;

    const handleRelease = (event: Event) => {
      if (cancelled || event.currentTarget !== lock) {
        return;
      }

      setWakeLockActive(false);

      if (!document.hidden) {
        reportWakeLockFailure();
      }
    };

    const acquire = async () => {
      if (document.hidden || requesting || (lock && !lock.released)) {
        return;
      }

      requesting = true;

      try {
        const acquired = await wakeLock.request('screen');

        if (!cancelled) {
          if (!document.hidden) {
            if (lock) {
              lock.onrelease = null;
            }

            lock = acquired;
            lock.onrelease = handleRelease;

            if (lock.released) {
              reportWakeLockFailure();
            } else {
              setWakeLockActive(true);
            }

            return;
          }
        }

        await acquired.release();
      } catch {
        if (document.hidden) {
          return;
        }

        if (!cancelled) {
          reportWakeLockFailure();
        }
      } finally {
        requesting = false;
      }
    };

    const handleVisibility = () => {
      if (document.hidden) {
        setWakeLockActive(false);
      } else {
        void acquire();
      }
    };
    document.addEventListener('visibilitychange', handleVisibility);
    void acquire();

    return () => {
      cancelled = true;
      document.removeEventListener('visibilitychange', handleVisibility);

      if (lock) {
        lock.onrelease = null;
        void lock.release();
      }
    };
  }, [keepAwake, wakeLock]);

  const toggleFullscreen = async () => {
    setHasError(false);

    try {
      if (document.fullscreenElement) {
        await document.exitFullscreen();
      } else {
        await document.documentElement.requestFullscreen();
      }
    } catch {
      setHasError(true);
    }
  };

  const toggleKeepAwake = async () => {
    setWakeLockFailed(false);
    setWakeLockActive(false);
    setKeepAwake(!keepAwake);

    if (!canTryVideoFallback) {
      return;
    }

    if (videoFallback.current) {
      const video = videoFallback.current;
      videoFallback.current = null;
      video.stop();

      return;
    }

    const reportVideoFailure = () => {
      if (videoFallback.current !== attempt) {
        return;
      }

      videoFallback.current = null;
      attempt.stop();
      setKeepAwake(false);
      setWakeLockActive(false);
      setWakeLockFailed(true);
      revealControls();
    };

    const attempt = createKeepAwakeVideo(reportVideoFailure);
    videoFallback.current = attempt;

    try {
      await attempt.play();

      if (videoFallback.current === attempt) {
        setWakeLockActive(true);
      }
    } catch {
      reportVideoFailure();
    }
  };

  const wakeLockPending = keepAwake && !wakeLockActive;
  const { icon: KeepAwakeIcon, description } = getKeepAwakeStatus({
    failed: wakeLockFailed,
    active: wakeLockActive,
    pending: wakeLockPending,
    videoFallback: canTryVideoFallback,
  });
  const keepAwakeDescription = description ? t(description) : undefined;

  const label = t(
    isFullscreen
      ? 'settingsPage.remote.exitFullscreen'
      : 'settingsPage.remote.enterFullscreen'
  );
  const Icon = isFullscreen ? Minimize : Maximize;

  return (
    <div className={cx(styles.controls, controlsVisible && styles.visible)}>
      <RemotePageNavigation iconSize={ICON_SIZE} />
      {hasError && (
        <output className={styles.error}>
          {t('settingsPage.remote.fullscreenFailed')}
        </output>
      )}
      {(wakeLock || canTryVideoFallback) && (
        <button
          type="button"
          className={cx(styles.button, wakeLockFailed && styles.buttonFailed)}
          aria-pressed={wakeLockActive}
          aria-busy={wakeLockPending}
          aria-describedby={
            keepAwakeDescription ? keepAwakeDescriptionId : undefined
          }
          onClick={() => void toggleKeepAwake()}
        >
          <KeepAwakeIcon size={ICON_SIZE} aria-hidden />
          {t('settingsPage.remote.keepAwake')}
          {keepAwakeDescription && (
            <span id={keepAwakeDescriptionId} hidden>
              {keepAwakeDescription}
            </span>
          )}
        </button>
      )}
      {document.fullscreenEnabled && (
        <button
          type="button"
          className={styles.button}
          aria-label={label}
          title={label}
          onClick={() => void toggleFullscreen()}
        >
          <Icon size={ICON_SIZE} aria-hidden />
        </button>
      )}
    </div>
  );
});
