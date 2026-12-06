import '../styles/winter-effects.css';

const DROP_PATTERN = [0.62, 0.95, 0.72, 1, 0.55, 0.88, 0.68, 0.98];
const BULB_COLORS = {
  warm: ['#ffe2a0', '#ffcc70', '#ffecb3', '#ffc060'],
  gold: ['#fff4d6', '#ffbf4b', '#ffd278', '#ffb759'],
  ice: ['#ebf8ff', '#b0e0ff', '#7dc6ff', '#ffffff'],
  multi: ['#ff6b6b', '#ffd166', '#4ade80', '#38bdf8', '#e879f9'],
};
const MOBILE_WIDTH = 640;
const POINTER_RADIUS = 52;
const MAX_POINTER_IMPULSE = 45;
const SPRING_STRENGTH = 9.5;
const SPRING_DAMPING = 0.18;

const bulbIntensity = (mode, strand, bulb, seconds) => {
  switch (mode) {
    case 'waterfall': {
      const flow = (seconds * 2.4 - bulb.height / 78 + strand.index * 0.37) % 1;
      const wrapped = flow < 0 ? flow + 1 : flow;

      return 0.14 + 0.86 * Math.max(0, 1 - wrapped * 1.45) ** 2.2;
    }
    case 'wave':
      return (
        0.2 +
        0.8 *
          (Math.sin(seconds * 2.2 - strand.index * 0.42 - bulb.height * 0.012) +
            1) *
          0.5
      );
    case 'sparkle': {
      const first = Math.sin(seconds * 3.1 + bulb.phase + bulb.sparkleOffset);
      const second = Math.cos(seconds * 1.9 - bulb.phase * 1.3);

      return 0.15 + 0.85 * Math.max(0, first * second) ** 3.2;
    }
    case 'chase':
      return strand.index % 4 === Math.floor(seconds * 3.2) % 4
        ? 0.65 + 0.35 * Math.sin(seconds * 6 + bulb.height * 0.04)
        : 0.14;
    case 'steady':
      return 0.88 + 0.12 * Math.sin(seconds * 1.1 + bulb.phase);
    default: {
      const wave = Math.sin(seconds * bulb.twinkleSpeed + bulb.phase);

      return 0.28 + 0.72 * ((wave + 1) * 0.5) ** 1.6;
    }
  }
};

const drawBulb = (context, bulb, stemX, stemY, intensity) => {
  const lightX = stemX + bulb.stem;
  const lightY = stemY + 1.5;

  context.beginPath();
  context.moveTo(stemX, stemY);
  context.lineTo(lightX, lightY);
  context.lineWidth = 0.7;
  context.stroke();

  const glowRadius = (10 + bulb.radius * 4.5) * (0.65 + intensity * 0.55);
  const halo = context.createRadialGradient(
    lightX,
    lightY,
    0.3,
    lightX,
    lightY,
    glowRadius
  );
  const haloAlpha = Math.min(0.85, 0.55 * intensity);

  halo.addColorStop(0, `rgba(255, 255, 255, ${Math.min(1, 0.9 * intensity)})`);
  halo.addColorStop(0.22, `rgba(${bulb.rgb}, ${haloAlpha})`);
  halo.addColorStop(0.58, `rgba(${bulb.rgb}, ${haloAlpha * 0.28})`);
  halo.addColorStop(1, `rgba(${bulb.rgb}, 0)`);
  context.beginPath();
  context.arc(lightX, lightY, glowRadius, 0, Math.PI * 2);
  context.fillStyle = halo;
  context.fill();

  if (intensity > 0.78) {
    const flareLength = 5 + intensity * 4.5;
    const flareAlpha = Math.min(0.7, (intensity - 0.72) * 1.1);
    context.save();
    context.strokeStyle = `rgba(255, 255, 255, ${flareAlpha})`;
    context.beginPath();
    context.moveTo(lightX - flareLength, lightY);
    context.lineTo(lightX + flareLength, lightY);
    context.moveTo(lightX, lightY - flareLength);
    context.lineTo(lightX, lightY + flareLength);
    context.stroke();
    context.restore();
  }

  context.beginPath();
  context.arc(
    lightX,
    lightY,
    bulb.radius * (0.85 + intensity * 0.2),
    0,
    Math.PI * 2
  );
  context.fillStyle = `rgba(255, 255, 255, ${Math.min(1, 0.7 + intensity * 0.3)})`;
  context.fill();
};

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
  const pointer = { x: undefined, y: undefined, travel: 0 };
  const listeners = new AbortController();
  const { signal } = listeners;
  const palette = BULB_COLORS[color].map((hex) =>
    [1, 3, 5]
      .map((start) => Number.parseInt(hex.slice(start, start + 2), 16))
      .join(', ')
  );

  const drawGarland = (seconds, elapsed) => {
    const top = Math.max(0, header?.getBoundingClientRect().bottom ?? 0) + 3;
    context.strokeStyle = 'rgba(125, 137, 154, 0.5)';
    context.lineWidth = 1.4;
    context.beginPath();
    context.moveTo(0, top);

    for (const strand of strands) {
      context.quadraticCurveTo(strand.x - 12, top + 5, strand.x, top);
    }

    context.lineTo(width, top);
    context.stroke();

    for (const strand of strands) {
      if (animate) {
        const wind =
          Math.sin(seconds * strand.swaySpeed + strand.phase) * 0.028;
        const distance = Math.abs(strand.x - pointer.x);
        strand.velocity += (wind - strand.angle) * SPRING_STRENGTH * elapsed;

        if (
          distance < POINTER_RADIUS &&
          pointer.y >= top &&
          pointer.y <= top + strand.drop + 35
        ) {
          strand.velocity +=
            pointer.travel * (1 - distance / POINTER_RADIUS) * 0.035;
        }

        strand.velocity *= SPRING_DAMPING ** elapsed;
        strand.angle = Math.max(
          -0.48,
          Math.min(0.48, strand.angle + strand.velocity * elapsed)
        );
      }

      const endX = strand.x + Math.sin(strand.angle) * strand.drop;
      const endY = top + Math.cos(strand.angle) * strand.drop;
      const middleX =
        strand.x + Math.sin(strand.angle * 0.45) * strand.drop * 0.52;
      const middleY = top + Math.cos(strand.angle * 0.45) * strand.drop * 0.52;

      context.beginPath();
      context.moveTo(strand.x, top);
      context.quadraticCurveTo(middleX, middleY, endX, endY);
      context.lineWidth = 0.9;
      context.stroke();

      for (const bulb of strand.bulbs) {
        const progress = bulb.height / strand.drop;
        const remaining = 1 - progress;
        const middleWeight = 2 * remaining * progress;
        const bulbX =
          remaining ** 2 * strand.x +
          middleWeight * middleX +
          progress ** 2 * endX;
        const bulbY =
          remaining ** 2 * top + middleWeight * middleY + progress ** 2 * endY;
        const glow = animate
          ? bulbIntensity(mode, strand, bulb, seconds * speed)
          : 0.85;
        drawBulb(context, bulb, bulbX, bulbY, glow * brightness);
      }
    }

    pointer.travel = 0;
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
      drawGarland(seconds, elapsed);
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
      : (header?.offsetHeight ?? 0) + maxDrop + 40;
    const scale = Math.min(window.devicePixelRatio || 1, 2);

    layer.style.height = height + 'px';
    layer.width = Math.ceil(width * scale);
    layer.height = Math.ceil(height * scale);
    context.setTransform(scale, 0, 0, scale, 0, 0);

    const strandCount = Math.max(1, Math.round(width / (mobile ? 34 : 42)));
    strands = garland
      ? Array.from({ length: strandCount }, (_, index) => {
          const jitter = ((index * 37) % 19) - 9;
          const drop = Math.max(
            65,
            maxDrop * DROP_PATTERN[index % DROP_PATTERN.length] + jitter
          );
          const bulbStep = mobile ? 22 : 24;
          const bulbs = [];

          for (let distance = 16; distance <= drop - 4;) {
            const bulbIndex = bulbs.length;
            const side = bulbIndex % 2 === 0 ? -1 : 1;
            bulbs.push({
              height: distance,
              phase: Math.random() * Math.PI * 2,
              twinkleSpeed: 1.4 + Math.random() * 2.2,
              sparkleOffset: Math.random() * 10,
              stem: side * (4.2 + ((index * 7 + bulbIndex * 13) % 4)),
              radius: 1.7 + (bulbIndex % 3) * 0.25,
              rgb: palette[((index + bulbIndex) % 12) % palette.length],
            });
            distance += bulbStep + ((bulbs.length * 5) % 4) - 1;
          }

          return {
            index,
            x: ((index + 0.5) * width) / strandCount,
            drop,
            phase: index * 0.7,
            swaySpeed: 0.75 + Math.random() * 0.45,
            angle: 0,
            velocity: 0,
            bulbs,
          };
        })
      : [];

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
      pointer.travel = 0;
    };

    window.addEventListener(
      'pointermove',
      (event) => {
        if (event.target.closest?.('.site-header, .mobile-drawer')) {
          resetPointer();

          return;
        }

        const travel =
          pointer.travel + event.clientX - (pointer.x ?? event.clientX);
        pointer.travel = Math.max(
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
