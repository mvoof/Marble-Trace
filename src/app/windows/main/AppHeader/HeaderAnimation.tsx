import { useEffect, useLayoutEffect, useRef } from 'react';
import { observer } from 'mobx-react-lite';
import { useSimStore } from '@entities/sim/sim-context';
import { useHeaderAppearanceStore } from '@features/header-appearance/header-appearance-context';
import {
  advanceWaveClock,
  INITIAL_WAVE_CLOCK,
  waveLines,
  type WaveLine,
} from './header-wave';
import { createGarlandRenderer } from './header-garland.js';
import { isMainWindowWatched } from '../main-window-visibility';
import styles from './HeaderAnimation.module.scss';

/** Backing-store resolution cap: the wave is too soft to need more. */
const MAX_PIXEL_RATIO = 2;
/** Height of the fill under the first line, from the header's bottom, in px. */
const FILL_HEIGHT = 16;
/** How far either side of its peak a line drops to its shoulder strength. */
const STROKE_FADE_SPAN = 0.35;
/** The line's strength at the shoulders, as a share of its peak. */
const SHOULDER_STRENGTH = 0.5;
/** Keeps the shoulder stops off the gradient's ends, where it is transparent. */
const FADE_STOP_MARGIN = 0.02;
const POINTER_BAND_HEIGHT = 24;
const POINTER_LIFT = 10;
const POINTER_EASING = 14;
const MAX_GARLAND_FRAME_SECONDS = 0.05;

const rgba = ([red, green, blue]: WaveLine['rgb'], alpha: number) =>
  `rgba(${red},${green},${blue},${alpha})`;

const drawLine = (
  context: CanvasRenderingContext2D,
  line: WaveLine,
  width: number,
  height: number
) => {
  if (line.fillAlpha > 0) {
    const fill = context.createLinearGradient(
      0,
      height - FILL_HEIGHT,
      0,
      height
    );

    fill.addColorStop(0, rgba(line.rgb, 0));
    fill.addColorStop(1, rgba(line.rgb, line.fillAlpha));

    context.beginPath();
    context.moveTo(0, height);

    for (const point of line.points) {
      context.lineTo(point.x, point.y);
    }

    context.lineTo(width, height);
    context.closePath();
    context.fillStyle = fill;
    context.fill();
  }

  // Brightest over the main bump, fading out toward both ends.
  const peak = line.peakShare;
  const stroke = context.createLinearGradient(0, 0, width, 0);

  stroke.addColorStop(0, rgba(line.rgb, 0));
  stroke.addColorStop(
    Math.max(FADE_STOP_MARGIN, peak - STROKE_FADE_SPAN),
    rgba(line.rgb, line.alpha * SHOULDER_STRENGTH)
  );
  stroke.addColorStop(peak, rgba(line.rgb, line.alpha));
  stroke.addColorStop(
    Math.min(1 - FADE_STOP_MARGIN, peak + STROKE_FADE_SPAN),
    rgba(line.rgb, line.alpha * SHOULDER_STRENGTH)
  );
  stroke.addColorStop(1, rgba(line.rgb, 0));

  context.beginPath();
  line.points.forEach((point, index) => {
    if (index === 0) {
      context.moveTo(point.x, point.y);
    } else {
      context.lineTo(point.x, point.y);
    }
  });
  context.strokeStyle = stroke;
  context.lineWidth = line.lineWidth;
  context.stroke();
};

/** Pause the decoration when WebView2 is behind the game or minimised. */
export const HeaderAnimation = observer(({ holiday }: { holiday: boolean }) => {
  const sim = useSimStore();
  const { holidayOptions } = useHeaderAppearanceStore();
  const isConnected = sim.status === 'connected';
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const isConnectedRef = useRef(isConnected);
  const holidayOptionsRef = useRef(holidayOptions);
  // Redraws a paused wave after the sim's state changes; set by the loop's effect.
  const redrawHeldFrameRef = useRef<() => void>(() => {});

  useLayoutEffect(() => {
    const canvas = canvasRef.current;
    const context = canvas?.getContext('2d');
    const header = canvas?.parentElement;

    if (!canvas || !context || !header) {
      return;
    }

    let width = 0;
    let height = 0;
    let clock = INITIAL_WAVE_CLOCK;
    let frameHandle = 0;
    let lastTimestamp = 0;
    let pointerPosition = 0;
    let pointerLift = 0;
    let targetLift = 0;
    const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
    const garland = holiday ? createGarlandRenderer() : undefined;
    const canInteract = () => isMainWindowWatched() && !reducedMotion.matches;

    const clearPointer = () => {
      targetLift = 0;
      garland?.clearPointer();
    };

    const trackPointer = (event: PointerEvent) => {
      const bounds = header.getBoundingClientRect();
      if (event.pointerType !== 'mouse' || !canInteract()) {
        clearPointer();

        return;
      }

      if (garland) {
        garland.movePointer(
          event.clientX - bounds.left,
          event.clientY - bounds.top
        );

        return;
      }

      if (bounds.bottom - event.clientY > POINTER_BAND_HEIGHT) {
        clearPointer();

        return;
      }

      pointerPosition = event.clientX - bounds.left;
      targetLift = POINTER_LIFT;
    };

    const draw = (elapsedSeconds: number) => {
      context.clearRect(0, 0, width, height);

      if (garland) {
        const seconds = Math.min(
          MAX_GARLAND_FRAME_SECONDS,
          Math.max(0, elapsedSeconds)
        );
        garland.draw(
          context,
          seconds,
          reducedMotion.matches,
          holidayOptionsRef.current
        );

        return;
      }

      const lines = waveLines({
        width,
        height,
        phase: clock.phase,
        liveness: clock.liveness,
        pointer: { position: pointerPosition, lift: pointerLift },
      });

      for (const line of lines) {
        drawLine(context, line, width, height);
      }
    };

    const tapGarland = (event: PointerEvent) => {
      if (event.button === 0 && canInteract()) {
        const bounds = header.getBoundingClientRect();
        garland?.movePointer(
          event.clientX - bounds.left,
          event.clientY - bounds.top,
          true
        );
      }
    };

    const step = (elapsedSeconds: number) => {
      pointerLift +=
        (targetLift - pointerLift) *
        (1 - Math.exp(-POINTER_EASING * Math.max(0, elapsedSeconds)));
      clock = advanceWaveClock(clock, elapsedSeconds, {
        isWatched: isMainWindowWatched(),
        isConnected: isConnectedRef.current,
      });
      draw(elapsedSeconds);
    };

    const render = (timestamp: number) => {
      step((timestamp - lastTimestamp) / 1000);
      lastTimestamp = timestamp;
      frameHandle = requestAnimationFrame(render);
    };

    const syncLoop = () => {
      const isRunning = frameHandle !== 0;
      const shouldRun = holiday ? canInteract() : isMainWindowWatched();

      if (reducedMotion.matches) {
        clearPointer();
        pointerLift = 0;
      }

      if (shouldRun && !isRunning) {
        lastTimestamp = performance.now();
        frameHandle = requestAnimationFrame(render);
      } else if (!shouldRun && isRunning) {
        cancelAnimationFrame(frameHandle);
        frameHandle = 0;
        clearPointer();
        pointerLift = 0;
        // The held frame shows the sim's state as it is.
        step(0);
      }
    };

    const resize = () => {
      const pixelRatio = Math.min(
        window.devicePixelRatio || 1,
        MAX_PIXEL_RATIO
      );
      const box = canvas.getBoundingClientRect();

      width = box.width;
      height = box.height;
      canvas.width = Math.round(width * pixelRatio);
      canvas.height = Math.round(height * pixelRatio);
      context.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
      garland?.resize(width, height);

      // Resizing the backing store clears it; a held frame would go blank.
      if (frameHandle === 0) {
        step(0);
      }
    };

    redrawHeldFrameRef.current = () => {
      if (frameHandle === 0) {
        step(0);
      }
    };

    const resizeObserver = new ResizeObserver(resize);

    resizeObserver.observe(canvas);
    resize();
    syncLoop();
    header.addEventListener('pointermove', trackPointer);
    header.addEventListener('pointerdown', tapGarland);
    header.addEventListener('pointerleave', clearPointer);
    reducedMotion.addEventListener('change', syncLoop);
    window.addEventListener('focus', syncLoop);
    window.addEventListener('blur', syncLoop);
    document.addEventListener('visibilitychange', syncLoop);

    return () => {
      cancelAnimationFrame(frameHandle);
      resizeObserver.disconnect();
      redrawHeldFrameRef.current = () => {};
      header.removeEventListener('pointermove', trackPointer);
      header.removeEventListener('pointerdown', tapGarland);
      header.removeEventListener('pointerleave', clearPointer);
      reducedMotion.removeEventListener('change', syncLoop);
      window.removeEventListener('focus', syncLoop);
      window.removeEventListener('blur', syncLoop);
      document.removeEventListener('visibilitychange', syncLoop);
    };
  }, [holiday]);

  useEffect(() => {
    isConnectedRef.current = isConnected;
    holidayOptionsRef.current = holidayOptions;
    redrawHeldFrameRef.current();
  }, [isConnected, holidayOptions]);

  return (
    <canvas ref={canvasRef} className={styles.canvas} aria-hidden="true" />
  );
});
