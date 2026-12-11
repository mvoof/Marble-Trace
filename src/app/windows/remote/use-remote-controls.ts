import { useCallback, useEffect, useRef, useState } from 'react';

const CONTROLS_VISIBLE_MS = 3000;

export const useRemoteControls = () => {
  const [isFullscreen, setIsFullscreen] = useState(() =>
    Boolean(document.fullscreenElement)
  );
  const [controlsVisible, setControlsVisible] = useState(false);
  const hideTimer = useRef<number | undefined>(undefined);
  const controlsRef = useRef<HTMLDivElement>(null);
  const pointerPressedRef = useRef(false);
  const revealControls = useCallback(() => {
    setControlsVisible(true);
    window.clearTimeout(hideTimer.current);
    hideTimer.current = window.setTimeout(
      () => setControlsVisible(false),
      CONTROLS_VISIBLE_MS
    );
  }, []);
  useEffect(() => {
    const trackPointerPress = (event: PointerEvent) => {
      pointerPressedRef.current =
        event.pointerType === 'touch' ||
        event.pointerType === 'mouse' ||
        event.pointerType === 'pen';
    };

    const resetPointerPress = () => {
      pointerPressedRef.current = false;
    };

    const revealOnClick = (event: MouseEvent) => {
      const pointerClick = pointerPressedRef.current && event.detail > 0;
      resetPointerPress();
      revealControls();

      const controls = controlsRef.current;
      const focused = document.activeElement;
      const target = event.target;

      if (
        pointerClick &&
        controls &&
        focused instanceof HTMLElement &&
        controls.contains(focused) &&
        target instanceof Element &&
        (!controls.contains(target) || target.closest('button') === focused)
      ) {
        focused.blur();
      }
    };

    const revealOnMouseMove = (event: PointerEvent) => {
      if (event.pointerType === 'mouse') {
        revealControls();
      }
    };

    const updateFullscreen = () => {
      setIsFullscreen(Boolean(document.fullscreenElement));
      setControlsVisible(false);
    };

    document.addEventListener('pointerdown', trackPointerPress, true);
    document.addEventListener('pointercancel', resetPointerPress, true);
    document.addEventListener('keydown', resetPointerPress, true);
    document.addEventListener('click', revealOnClick, true);
    document.addEventListener('pointermove', revealOnMouseMove);
    document.addEventListener('fullscreenchange', updateFullscreen);

    return () => {
      document.removeEventListener('pointerdown', trackPointerPress, true);
      document.removeEventListener('pointercancel', resetPointerPress, true);
      document.removeEventListener('keydown', resetPointerPress, true);
      document.removeEventListener('click', revealOnClick, true);
      document.removeEventListener('pointermove', revealOnMouseMove);
      document.removeEventListener('fullscreenchange', updateFullscreen);
      window.clearTimeout(hideTimer.current);
    };
  }, [revealControls]);

  return { controlsRef, controlsVisible, isFullscreen, revealControls };
};
