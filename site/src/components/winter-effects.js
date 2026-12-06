import '../styles/winter-effects.css';

const DROP_PATTERN = [0.62, 0.95, 0.72, 1, 0.55, 0.88, 0.68, 0.98];
const BULB_COLORS = ['#ffe2a0', '#ffcc70', '#ffecb3', '#ffc060'];
const MOBILE_WIDTH = 640;

export const mountWinterEffects = ({ garland, snow, animate }) => {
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
  let strands;
  let flakes;
  let frame;
  let previousTime;
  const pointer = { x: -Infinity, y: -Infinity };
  const listeners = new AbortController();
  const { signal } = listeners;

  const drawGarland = (seconds) => {
    context.strokeStyle = 'rgba(125, 137, 154, 0.5)';
    context.beginPath();
    context.moveTo(0, 3);

    for (const strand of strands) {
      context.quadraticCurveTo(strand.x - 12, 8, strand.x, 3);
    }

    context.lineTo(width, 3);
    context.stroke();

    for (const strand of strands) {
      const sway = animate ? Math.sin(seconds * 1.5 + strand.phase) * 4 : 0;
      const distance = strand.x - pointer.x;
      const influence =
        Math.abs(distance) < 70 && pointer.y < strand.drop
          ? (1 - Math.abs(distance) / 70) * Math.sign(distance) * 15
          : 0;
      const endX = strand.x + sway + influence;

      context.beginPath();
      context.moveTo(strand.x, 3);
      context.quadraticCurveTo(strand.x, strand.drop * 0.5, endX, strand.drop);
      context.stroke();

      for (const [index, bulb] of strand.bulbs.entries()) {
        const progress = bulb.height / strand.drop;
        const side = index % 2 === 0 ? -1 : 1;
        const bulbX = strand.x + (endX - strand.x) * progress ** 2 + side * 2;
        const glow = animate
          ? 0.65 + 0.35 * Math.sin(seconds * 2 + bulb.phase)
          : 0.85;

        context.globalAlpha = glow;
        context.drawImage(bulb.light, bulbX - 10, bulb.height - 10);
      }
    }

    context.globalAlpha = 1;
  };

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
      drawGarland(seconds);
    }

    if (animate) {
      frame = requestAnimationFrame(draw);
    }
  };

  const lights = garland
    ? BULB_COLORS.map((color) => {
        const sprite = document.createElement('canvas');
        sprite.width = sprite.height = 20;
        const brush = sprite.getContext('2d');
        const halo = brush.createRadialGradient(10, 10, 0, 10, 10, 10);
        halo.addColorStop(0, color);
        halo.addColorStop(0.15, color);
        halo.addColorStop(1, 'transparent');
        brush.fillStyle = halo;
        brush.fillRect(0, 0, 20, 20);

        return sprite;
      })
    : [];

  const resize = () => {
    width = Math.max(1, window.innerWidth);
    const mobile = width < MOBILE_WIDTH;
    const maxDrop = mobile ? 120 : 180;
    height = snow ? Math.max(1, window.innerHeight) : maxDrop + 16;
    const scale = Math.min(window.devicePixelRatio || 1, 2);

    layer.style.height = height + 'px';
    layer.width = Math.ceil(width * scale);
    layer.height = Math.ceil(height * scale);
    context.setTransform(scale, 0, 0, scale, 0, 0);

    const strandCount = Math.max(1, Math.round(width / (mobile ? 34 : 42)));
    strands = garland
      ? Array.from({ length: strandCount }, (_, index) => {
          const drop = maxDrop * DROP_PATTERN[index % DROP_PATTERN.length];

          return {
            x: ((index + 0.5) * width) / strandCount,
            drop,
            phase: index * 0.7,
            bulbs: Array.from(
              { length: Math.floor(drop / 14) },
              (_, bulbIndex) => ({
                height: (bulbIndex + 1) * 14,
                phase: Math.random() * Math.PI * 2,
                light: lights[(index + bulbIndex) % lights.length],
              })
            ),
          };
        })
      : [];

    flakes = snow
      ? Array.from({ length: mobile ? 45 : 85 }, () => ({
          x: Math.random() * width,
          y: Math.random() * height,
          radius: 0.7 + Math.random() * 1.8,
          speed: 18 + Math.random() * 50,
          phase: Math.random() * Math.PI * 2,
        }))
      : [];

    cancelAnimationFrame(frame);
    draw(performance.now());
  };

  if (garland && animate) {
    window.addEventListener(
      'pointermove',
      (event) => {
        pointer.x = event.clientX;
        pointer.y = event.clientY;
      },
      { passive: true, signal }
    );
    document.documentElement.addEventListener(
      'pointerleave',
      () => {
        pointer.x = -Infinity;
        pointer.y = -Infinity;
      },
      { signal }
    );
  }

  window.addEventListener('resize', resize, { signal });
  resize();

  return () => {
    listeners.abort();
    cancelAnimationFrame(frame);
    layer.remove();
  };
};
