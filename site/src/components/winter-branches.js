import { createGarlandRenderer } from '../../../src/app/windows/main/AppHeader/header-garland.js';

const MIN_LAYOUT_HEIGHT = 80;
export const mountWinterBranches = ({ animate, speed, options }) => {
  const header = document.querySelector('.site-header');
  const layer = document.createElement('canvas');
  const context = layer.getContext('2d');

  if (!header || !context) {
    return undefined;
  }

  layer.className = 'winter-branches';
  layer.setAttribute('aria-hidden', 'true');
  header.prepend(layer);
  header.classList.add('has-winter-branches');

  const garland = createGarlandRenderer();
  const listeners = new AbortController();
  const { signal } = listeners;
  let width = 0;
  let height = 0;
  let fit = 1;
  let frame = 0;
  let previousTime;

  const draw = (timestamp) => {
    frame = 0;
    const elapsed = animate
      ? Math.min((timestamp - (previousTime ?? timestamp)) / 1000, 0.05)
      : 0;
    previousTime = timestamp;
    context.clearRect(0, 0, width / fit, height / fit);
    garland.draw(context, elapsed * speed, !animate, options);

    if (
      animate &&
      !document.hidden &&
      !header.classList.contains('is-hidden')
    ) {
      frame = requestAnimationFrame(draw);
    }
  };

  const refresh = () => {
    cancelAnimationFrame(frame);
    previousTime = undefined;
    draw(performance.now());
  };

  const resize = () => {
    width = header.clientWidth;
    height = header.clientHeight;
    const pixelRatio = Math.min(window.devicePixelRatio || 1, 2);
    const layoutHeight = Math.max(height, MIN_LAYOUT_HEIGHT);
    fit = height / layoutHeight || 1;
    const scale = pixelRatio * fit;
    layer.width = Math.ceil(width * pixelRatio);
    layer.height = Math.ceil(height * pixelRatio);
    context.setTransform(scale, 0, 0, scale, 0, 0);
    garland.resize(width / fit, layoutHeight);
    refresh();
  };

  if (animate) {
    const movePointer = (event, burst = false) => {
      const bounds = header.getBoundingClientRect();
      garland.movePointer(
        (event.clientX - bounds.left) / fit,
        (event.clientY - bounds.top) / fit,
        burst
      );
    };

    header.addEventListener('pointermove', (event) => movePointer(event), {
      passive: true,
      signal,
    });
    header.addEventListener(
      'pointerdown',
      (event) => {
        if (event.button === 0) {
          movePointer(event, true);
        }
      },
      { passive: true, signal }
    );
    header.addEventListener('pointerleave', garland.clearPointer, { signal });
    document.addEventListener('visibilitychange', refresh, { signal });
  }

  const sizeObserver = new ResizeObserver(resize);
  sizeObserver.observe(header);
  const visibilityObserver = new MutationObserver(refresh);
  visibilityObserver.observe(header, {
    attributes: true,
    attributeFilter: ['class'],
  });
  resize();

  return () => {
    listeners.abort();
    sizeObserver.disconnect();
    visibilityObserver.disconnect();
    cancelAnimationFrame(frame);
    layer.remove();
    header.classList.remove('has-winter-branches');
  };
};
