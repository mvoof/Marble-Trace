import { useEffect, useRef } from 'react';
import { createPortal } from 'react-dom';
import { observer } from 'mobx-react-lite';
import { createHolidayDust } from './AppHeader/header-garland.js';
import { isMainWindowWatched } from './main-window-visibility';
import styles from './HolidayCursor.module.scss';

const POINTER_THRESHOLD = 3.5;
const TRAIL_PARTICLES = 2;
const TRAIL_SPEED = 0.85;
const CLICK_PARTICLES = 12;
const CLICK_SPEED = 1.35;
const MAX_PIXEL_RATIO = 2;
const MAX_FRAME_SECONDS = 0.05;

export const HolidayCursor = observer(() => {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    const context = canvas?.getContext('2d');

    if (!canvas || !context) {
      return;
    }

    const dust = createHolidayDust();
    const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
    const canAnimate = () => isMainWindowWatched() && !reducedMotion.matches;
    let previous: { x: number; y: number } | undefined;
    let frame = 0;
    let lastTimestamp = 0;
    let width = 0;
    let height = 0;

    const resize = () => {
      width = window.innerWidth;
      height = window.innerHeight;
      const ratio = Math.min(window.devicePixelRatio || 1, MAX_PIXEL_RATIO);
      canvas.width = Math.round(width * ratio);
      canvas.height = Math.round(height * ratio);
      context.setTransform(ratio, 0, 0, ratio, 0, 0);
    };

    const draw = (timestamp: number) => {
      frame = 0;

      if (!canAnimate()) {
        reset();

        return;
      }

      const seconds = Math.min(
        MAX_FRAME_SECONDS,
        Math.max(0, (timestamp - lastTimestamp) / 1000)
      );
      lastTimestamp = timestamp;
      context.clearRect(0, 0, width, height);

      if (dust.step(seconds)) {
        dust.draw(context);
        frame = requestAnimationFrame(draw);
      }
    };

    const spawn = (event: PointerEvent, count: number, speed: number) => {
      dust.spawn(event.clientX, event.clientY, count, speed);

      if (!frame) {
        lastTimestamp = performance.now();
        frame = requestAnimationFrame(draw);
      }
    };

    const move = (event: PointerEvent) => {
      if (event.pointerType !== 'mouse' || !canAnimate()) {
        return;
      }

      const point = { x: event.clientX, y: event.clientY };
      const distance = previous
        ? Math.hypot(point.x - previous.x, point.y - previous.y)
        : 0;
      previous = point;

      if (distance > POINTER_THRESHOLD) {
        spawn(event, TRAIL_PARTICLES, TRAIL_SPEED);
      }
    };

    const burst = (event: PointerEvent) => {
      if (event.pointerType === 'mouse' && event.button === 0 && canAnimate()) {
        spawn(event, CLICK_PARTICLES, CLICK_SPEED);
      }
    };

    const reset = () => {
      cancelAnimationFrame(frame);
      frame = 0;
      previous = undefined;
      dust.reset();
      context.clearRect(0, 0, width, height);
    };

    resize();
    window.addEventListener('resize', resize);
    window.addEventListener('pointermove', move, {
      capture: true,
      passive: true,
    });
    window.addEventListener('pointerdown', burst, {
      capture: true,
      passive: true,
    });
    window.addEventListener('blur', reset);
    reducedMotion.addEventListener('change', reset);
    document.addEventListener('visibilitychange', reset);

    return () => {
      reset();
      window.removeEventListener('resize', resize);
      window.removeEventListener('pointermove', move, true);
      window.removeEventListener('pointerdown', burst, true);
      window.removeEventListener('blur', reset);
      reducedMotion.removeEventListener('change', reset);
      document.removeEventListener('visibilitychange', reset);
    };
  }, []);

  return createPortal(
    <canvas
      ref={canvasRef}
      className={styles.cursorTrail}
      aria-hidden="true"
    />,
    document.body
  );
});
