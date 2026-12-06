import '../styles/winter-effects.css';

const MOBILE_WIDTH = 640;

export const mountWinterSnow = ({ density, animate }) => {
  const layer = document.createElement('canvas');
  const context = layer.getContext('2d');

  if (!context) {
    return undefined;
  }

  layer.className = 'winter-effects';
  layer.setAttribute('aria-hidden', 'true');
  document.body.append(layer);

  let width;
  let height;
  let flakes;
  let frame;
  let previousTime;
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

    if (animate) {
      frame = requestAnimationFrame(draw);
    }
  };

  const resize = () => {
    width = Math.max(1, window.innerWidth);
    const mobile = width < MOBILE_WIDTH;
    height = Math.max(1, window.innerHeight);
    const scale = Math.min(window.devicePixelRatio || 1, 2);

    layer.style.height = height + 'px';
    layer.width = Math.ceil(width * scale);
    layer.height = Math.ceil(height * scale);
    context.setTransform(scale, 0, 0, scale, 0, 0);

    flakes = Array.from(
      { length: Math.round((mobile ? 45 : 85) * density) },
      () => ({
        x: Math.random() * width,
        y: Math.random() * height,
        radius: 0.7 + Math.random() * 1.8,
        speed: 18 + Math.random() * 50,
        phase: Math.random() * Math.PI * 2,
      })
    );

    cancelAnimationFrame(frame);
    draw(performance.now());
  };

  window.addEventListener('resize', resize, { signal });
  resize();

  return () => {
    listeners.abort();
    cancelAnimationFrame(frame);
    layer.remove();
  };
};
