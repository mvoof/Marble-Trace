import {
  useCallback,
  useEffect,
  useEffectEvent,
  useRef,
  useState,
} from 'react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Maximize, Minimize, Sun } from 'lucide-react';
import NoSleep from 'nosleep.js';

import { cx } from '@shared/lib/class-names';
import styles from './RemoteFullscreenButton.module.scss';

const ICON_SIZE = 20;
const CONTROLS_VISIBLE_MS = 3000;
const HINT_VISIBLE_MS = 8000;

export const RemoteFullscreenButton = observer(() => {
  const { t } = useTranslation('main-app');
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
  const videoFallback = useRef<NoSleep | null>(null);
  const hideTimer = useRef<number | undefined>(undefined);
  const revealControls = useCallback(() => {
    setControlsVisible(true);
    window.clearTimeout(hideTimer.current);
    hideTimer.current = window.setTimeout(
      () => setControlsVisible(false),
      wakeLock ? CONTROLS_VISIBLE_MS : HINT_VISIBLE_MS
    );
  }, [wakeLock]);
  const reportWakeLockFailure = useEffectEvent(() => {
    setWakeLockActive(false);
    setWakeLockFailed(true);
    setKeepAwake(false);
    revealControls();
  });

  useEffect(() => {
    const updateFullscreen = () => {
      setIsFullscreen(Boolean(document.fullscreenElement));
      setControlsVisible(false);
    };

    const stopVideoWhenHidden = () => {
      if (!document.hidden || !videoFallback.current) {
        return;
      }

      videoFallback.current.disable();
      videoFallback.current = null;
      setKeepAwake(false);
      setWakeLockActive(false);
    };

    document.addEventListener('click', revealControls, true);
    document.addEventListener('fullscreenchange', updateFullscreen);
    document.addEventListener('visibilitychange', stopVideoWhenHidden);

    return () => {
      document.removeEventListener('click', revealControls, true);
      document.removeEventListener('fullscreenchange', updateFullscreen);
      document.removeEventListener('visibilitychange', stopVideoWhenHidden);
      window.clearTimeout(hideTimer.current);
      videoFallback.current?.disable();
      videoFallback.current = null;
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
      videoFallback.current.disable();
      videoFallback.current = null;

      return;
    }

    const attempt = new NoSleep();
    videoFallback.current = attempt;

    try {
      await attempt.enable();

      if (videoFallback.current === attempt) {
        setWakeLockActive(true);
      }
    } catch {
      if (videoFallback.current === attempt) {
        attempt.disable();
        videoFallback.current = null;
        setKeepAwake(false);
        setWakeLockFailed(true);
        revealControls();
      }
    }
  };

  let wakeLockStatus: string;

  if (!wakeLock && !canTryVideoFallback) {
    wakeLockStatus = t('settingsPage.remote.keepAwakeUnsupported');
  } else if (wakeLockFailed) {
    wakeLockStatus = canTryVideoFallback
      ? t('settingsPage.remote.keepAwakeVideoFailed')
      : t('settingsPage.remote.keepAwakeFailed');
  } else if (wakeLockActive) {
    wakeLockStatus = canTryVideoFallback
      ? t('settingsPage.remote.keepAwakeVideoActive')
      : t('settingsPage.remote.keepAwakeActive');
  } else if (keepAwake) {
    wakeLockStatus = t('settingsPage.remote.keepAwakePending');
  } else {
    wakeLockStatus = canTryVideoFallback
      ? t('settingsPage.remote.keepAwakeVideoOff')
      : t('settingsPage.remote.keepAwakeOff');
  }

  const label = t(
    isFullscreen
      ? 'settingsPage.remote.exitFullscreen'
      : 'settingsPage.remote.enterFullscreen'
  );
  const Icon = isFullscreen ? Minimize : Maximize;

  return (
    <div className={cx(styles.controls, controlsVisible && styles.visible)}>
      {hasError && (
        <output className={styles.error}>
          {t('settingsPage.remote.fullscreenFailed')}
        </output>
      )}
      <output className={styles.status}>{wakeLockStatus}</output>
      {(wakeLock || canTryVideoFallback) && (
        <button
          type="button"
          className={styles.button}
          aria-pressed={keepAwake}
          onClick={() => void toggleKeepAwake()}
        >
          <Sun size={ICON_SIZE} aria-hidden />
          {t('settingsPage.remote.keepAwake')}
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
