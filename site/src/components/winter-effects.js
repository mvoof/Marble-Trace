import '../styles/winter-effects.css';

import { buildGarland, renderGarland } from './winter-garland.js';

const MOBILE_WIDTH = 640;
const MAX_POINTER_IMPULSE = 45;

export const mountWinterEffects = ({
  garland,
  snow,
  brightness,
  density,
  color,
  mode,
  speed,
  length,
  animate,
}) => {
  const layer = document.createElement('canvas');
  const context = layer.getContext('2d');
  const header = document.querySelector('.site-header');

  if (!context) {
    return undefined;
  }

  layer.className = 'winter-effects';
  layer.setAttribute('aria-hidden', 'true');
  document.body.append(layer);

  let width;
  let height;
  let strands;
  let flakes;
  let frame;
  let previousTime;
  let animTime = 0;
  const pointer = { x: undefined, y: undefined, vx: 0 };
  const listeners = new AbortController();
  const { signal } = listeners;
  const draw = (timestamp) => {
    const elapsed = Math.min(
      (timestamp - (previousTime ?? timestamp)) / 1000,
      0.05
    );
    previousTime = timestamp;
    const seconds = timestamp / 1000;

    context.clearRect(0, 0, width, height);

    if (snow) {
      context.fillStyle = 'rgba(255, 255, 255, 0.9)';
      context.strokeStyle = 'rgba(100, 125, 153, 0.48)';
      context.lineWidth = 1;

      for (const flake of flakes) {
        if (animate) {
          flake.x =
            (flake.x + Math.sin(seconds + flake.phase) * elapsed * 14 + width) %
            width;
          flake.y = (flake.y + flake.speed * elapsed) % height;
        }

        context.beginPath();
        context.arc(flake.x, flake.y, flake.radius, 0, Math.PI * 2);
        context.fill();
        context.stroke();
      }
    }

    if (garland) {
      const top = Math.max(0, header?.getBoundingClientRect().bottom ?? 0);
      const step = animate ? elapsed : 0;
      animTime += step * speed;
      context.save();
      context.translate(0, top);
      renderGarland(context, strands, width, {
        elapsed: step,
        animTime,
        pointer: { x: pointer.x, y: pointer.y - top, vx: pointer.vx },
        mode,
        colorId: color,
        brightness,
        isDark: true,
      });
      context.restore();
      pointer.vx *= 0.82;
    }

    if (animate) {
      frame = requestAnimationFrame(draw);
    }
  };

  const resize = () => {
    width = Math.max(1, window.innerWidth);
    const mobile = width < MOBILE_WIDTH;
    const maxDrop = (mobile ? 155 : 210) * length;
    height = snow
      ? Math.max(1, window.innerHeight)
      : (header?.offsetHeight ?? 0) + maxDrop + 70;
    const scale = Math.min(window.devicePixelRatio || 1, 2);

    layer.style.height = height + 'px';
    layer.width = Math.ceil(width * scale);
    layer.height = Math.ceil(height * scale);
    context.setTransform(scale, 0, 0, scale, 0, 0);

    strands = garland ? buildGarland(width, mobile, maxDrop) : [];

    flakes = snow
      ? Array.from(
          { length: Math.round((mobile ? 45 : 85) * density) },
          () => ({
            x: Math.random() * width,
            y: Math.random() * height,
            radius: 0.7 + Math.random() * 1.8,
            speed: 18 + Math.random() * 50,
            phase: Math.random() * Math.PI * 2,
          })
        )
      : [];

    cancelAnimationFrame(frame);
    draw(performance.now());
  };

  if (garland && animate) {
    const resetPointer = () => {
      pointer.x = undefined;
      pointer.y = undefined;
      pointer.vx = 0;
    };

    window.addEventListener(
      'pointermove',
      (event) => {
        if (event.target.closest?.('.site-header, .mobile-drawer')) {
          resetPointer();

          return;
        }

        const travel = event.clientX - (pointer.x ?? event.clientX);
        pointer.vx = Math.max(
          -MAX_POINTER_IMPULSE,
          Math.min(MAX_POINTER_IMPULSE, travel)
        );
        pointer.x = event.clientX;
        pointer.y = event.clientY;
      },
      { passive: true, signal }
    );
    document.documentElement.addEventListener('pointerleave', resetPointer, {
      signal,
    });
    window.addEventListener('pointercancel', resetPointer, { signal });
  }

  if (garland && !animate) {
    window.addEventListener('scroll', () => draw(performance.now()), {
      passive: true,
      signal,
    });
    header?.addEventListener('transitionend', () => draw(performance.now()), {
      signal,
    });
  }

  window.addEventListener('resize', resize, { signal });
  resize();

  return () => {
    listeners.abort();
    cancelAnimationFrame(frame);
    layer.remove();
  };
};
