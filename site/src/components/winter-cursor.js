import { createHolidayDust } from '../../../src/app/windows/main/AppHeader/header-garland.js';

const MOVE_THRESHOLD = 3.5;
const MAX_FRAME_SECONDS = 0.05;

export const mountWinterCursor = () => {
  const layer = document.createElement('canvas');
  const context = layer.getContext('2d');

  if (!context) {
    return undefined;
  }

  layer.className = 'winter-cursor';
  layer.setAttribute('aria-hidden', 'true');
  document.body.append(layer);

  const dust = createHolidayDust();
  const listeners = new AbortController();
  const { signal } = listeners;
  let previous;
  let accumulatedTravel = 0;
  let frame = 0;
  let previousTime;
  let width;
  let height;

  const resize = () => {
    width = window.innerWidth;
    height = window.innerHeight;
    const pixelRatio = Math.min(window.devicePixelRatio || 1, 2);
    layer.width = Math.ceil(width * pixelRatio);
    layer.height = Math.ceil(height * pixelRatio);
    context.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
  };

  const draw = (timestamp) => {
    frame = 0;
    const seconds = Math.min(
      MAX_FRAME_SECONDS,
      (timestamp - previousTime) / 1000
    );
    previousTime = timestamp;
    context.clearRect(0, 0, width, height);

    if (dust.step(Math.max(0, seconds))) {
      dust.draw(context);
      frame = requestAnimationFrame(draw);
    }
  };

  const spawn = (event, count, speed) => {
    accumulatedTravel = 0;
    dust.spawn(event.clientX, event.clientY, count, speed);

    if (!frame) {
      previousTime = performance.now();
      frame = requestAnimationFrame(draw);
    }
  };

  const move = (event) => {
    if (event.pointerType !== 'mouse') {
      return;
    }

    const position = { x: event.clientX, y: event.clientY };
    if (previous) {
      accumulatedTravel += Math.hypot(
        position.x - previous.x,
        position.y - previous.y
      );
    }

    previous = position;

    if (accumulatedTravel >= MOVE_THRESHOLD) {
      spawn(event, 2, 0.85);
    }
  };

  const click = (event) => {
    if (event.pointerType === 'mouse' && event.button === 0) {
      spawn(event, 12, 1.35);
    }
  };

  const reset = () => {
    cancelAnimationFrame(frame);
    frame = 0;
    previous = undefined;
    accumulatedTravel = 0;
    dust.reset();
    context.clearRect(0, 0, width, height);
  };

  window.addEventListener('pointermove', move, {
    capture: true,
    passive: true,
    signal,
  });
  window.addEventListener('pointerdown', click, {
    capture: true,
    passive: true,
    signal,
  });
  window.addEventListener('resize', resize, { signal });
  window.addEventListener('blur', reset, { signal });
  document.addEventListener('visibilitychange', reset, { signal });
  resize();

  return () => {
    listeners.abort();
    reset();
    layer.remove();
  };
};
