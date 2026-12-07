import { useEffect, useState } from 'react';
import { observer } from 'mobx-react-lite';
import { useTranslation } from 'react-i18next';
import { Maximize, Minimize } from 'lucide-react';

import styles from './RemoteFullscreenButton.module.scss';

const ICON_SIZE = 20;

export const RemoteFullscreenButton = observer(() => {
  const { t } = useTranslation('main-app');
  const [isFullscreen, setIsFullscreen] = useState(() =>
    Boolean(document.fullscreenElement)
  );
  const [hasError, setHasError] = useState(false);

  useEffect(() => {
    const updateFullscreen = () =>
      setIsFullscreen(Boolean(document.fullscreenElement));
    document.addEventListener('fullscreenchange', updateFullscreen);

    return () =>
      document.removeEventListener('fullscreenchange', updateFullscreen);
  }, []);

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

  if (!document.fullscreenEnabled) {
    return null;
  }

  const label = t(
    isFullscreen
      ? 'settingsPage.remote.exitFullscreen'
      : 'settingsPage.remote.enterFullscreen'
  );
  const Icon = isFullscreen ? Minimize : Maximize;

  return (
    <div className={styles.controls}>
      {hasError && (
        <output className={styles.error}>
          {t('settingsPage.remote.fullscreenFailed')}
        </output>
      )}
      <button
        type="button"
        className={styles.button}
        aria-label={label}
        title={label}
        onClick={() => void toggleFullscreen()}
      >
        <Icon size={ICON_SIZE} aria-hidden />
      </button>
    </div>
  );
});
