// Canvas drawing and spring motion from the supplied HTML reference.
const MULTICOLOR_BULBS = [
  [255, 82, 82], // рубиновый
  [255, 206, 72], // тёплое золото
  [64, 226, 142], // изумрудный
  [82, 178, 255], // ледяной синий
  [255, 134, 208], // розовый
];

// Палитры шаров: золотой, рубиновый и жемчужно-белый
const BAUBLE_THEMES = {
  gold: {
    live: {
      dark: [132, 86, 24],
      mid: [224, 178, 92],
      light: [255, 246, 206],
      rim: [255, 212, 128],
    },
    rest: {
      dark: [58, 60, 66],
      mid: [118, 122, 130],
      light: [192, 196, 204],
      rim: [148, 152, 160],
    },
  },
  ruby: {
    live: {
      dark: [112, 8, 18],
      mid: [204, 22, 38],
      light: [255, 160, 162],
      rim: [255, 110, 78],
    },
    rest: {
      dark: [46, 48, 54],
      mid: [96, 100, 108],
      light: [168, 172, 180],
      rim: [122, 126, 134],
    },
  },
  pearl: {
    live: {
      dark: [148, 142, 138],
      mid: [236, 232, 226],
      light: [255, 255, 255],
      rim: [255, 234, 206],
    },
    rest: {
      dark: [72, 74, 80],
      mid: [146, 150, 158],
      light: [216, 220, 226],
      rim: [170, 174, 182],
    },
  },
};

// 2. ВСПОМОГАТЕЛЬНЫЕ МАТЕМАТИЧЕСКИЕ ФУНКЦИИ
const mixRgb = (from, to, share) => [
  Math.round(from[0] + (to[0] - from[0]) * share),
  Math.round(from[1] + (to[1] - from[1]) * share),
  Math.round(from[2] + (to[2] - from[2]) * share),
];

const rgba = ([r, g, b], a) => `rgba(${r},${g},${b},${a})`;

/** Детерминированный генератор (0..1) для стабильной хвои и украшений */
const hash = (n) => {
  const s = Math.sin(n * 127.1 + 311.7) * 43758.5453123;
  return s - Math.floor(s);
};

const SPRIG_W = 148;
const SPRIG_H = 88;
const SPRIG_VARIANTS = 4;

/** Заранее рендерит пышную еловую лапу на offscreen-холст */
const createSpruceSprigSprite = (variant, isLive) => {
  const off = document.createElement('canvas');
  off.width = SPRIG_W;
  off.height = SPRIG_H;
  const c = off.getContext('2d');

  const palette = isLive
    ? {
        stem: [54, 38, 22],
        deep: [10, 38, 22],
        mid: [24, 78, 44],
        bright: [56, 126, 70],
        tip: [110, 168, 108],
        frost: [224, 240, 248],
      }
    : {
        stem: [50, 52, 58],
        deep: [38, 41, 48],
        mid: [66, 70, 78],
        bright: [102, 108, 118],
        tip: [142, 148, 158],
        frost: [204, 210, 220],
      };

  const subTwigs = [
    {
      x0: 12,
      y0: SPRIG_H * 0.5,
      len: 112,
      angle: (hash(variant * 3.1) - 0.5) * 0.14,
      curve: (hash(variant * 5.3) - 0.5) * 14,
      width: 1.0,
    },
    {
      x0: 36,
      y0: SPRIG_H * 0.5,
      len: 66,
      angle: -0.44 - hash(variant * 7.7) * 0.16,
      curve: -6,
      width: 0.78,
    },
    {
      x0: 44,
      y0: SPRIG_H * 0.5,
      len: 62,
      angle: 0.42 + hash(variant * 9.1) * 0.16,
      curve: 6,
      width: 0.78,
    },
  ];

  const layers = [
    {
      color: palette.deep,
      alpha: 0.96,
      lenScale: 1.08,
      lineWidth: 1.9,
      density: 28,
    },
    {
      color: palette.mid,
      alpha: 0.92,
      lenScale: 0.96,
      lineWidth: 1.4,
      density: 34,
    },
    {
      color: palette.bright,
      alpha: 0.86,
      lenScale: 0.84,
      lineWidth: 1.05,
      density: 28,
    },
  ];

  c.lineCap = 'round';

  subTwigs.forEach((twig) => {
    const xEnd = twig.x0 + Math.cos(twig.angle) * twig.len;
    const yEnd = twig.y0 + Math.sin(twig.angle) * twig.len;
    c.beginPath();
    c.moveTo(twig.x0, twig.y0);
    c.quadraticCurveTo(
      (twig.x0 + xEnd) * 0.5,
      (twig.y0 + yEnd) * 0.5 + twig.curve,
      xEnd,
      yEnd
    );
    c.strokeStyle = rgba(palette.stem, 0.85);
    c.lineWidth = 2.6 * twig.width;
    c.stroke();
  });

  layers.forEach((layer, lIdx) => {
    subTwigs.forEach((twig, tIdx) => {
      const count = Math.round(layer.density * twig.width);
      const xEnd = twig.x0 + Math.cos(twig.angle) * twig.len;
      const yEnd = twig.y0 + Math.sin(twig.angle) * twig.len;
      const cx = (twig.x0 + xEnd) * 0.5;
      const cy = (twig.y0 + yEnd) * 0.5 + twig.curve;

      for (let i = 0; i <= count; i++) {
        const t = i / count;
        const inv = 1 - t;
        const px = inv * inv * twig.x0 + 2 * inv * t * cx + t * t * xEnd;
        const py = inv * inv * twig.y0 + 2 * inv * t * cy + t * t * yEnd;

        const dx = 2 * inv * (cx - twig.x0) + 2 * t * (xEnd - cx);
        const dy = 2 * inv * (cy - twig.y0) + 2 * t * (yEnd - cy);
        const tangent = Math.atan2(dy, dx);
        const profile = Math.sin(Math.pow(t, 0.72) * Math.PI * 0.92 + 0.14);

        for (const side of [-1, 1]) {
          const seed =
            variant * 1000 +
            lIdx * 200 +
            tIdx * 70 +
            i * 3 +
            (side > 0 ? 1 : 2);
          const r1 = hash(seed);
          const r2 = hash(seed + 13.7);

          const needleLen =
            (13 + r1 * 12) * profile * layer.lenScale * twig.width;
          const spread = (0.34 + r2 * 0.62) * side;
          const ang = tangent + spread;

          const nx = px + Math.cos(ang) * needleLen;
          const ny = py + Math.sin(ang) * needleLen;

          let col = layer.color;
          if (lIdx === 2 && r1 > 0.68) col = palette.tip;
          if (lIdx === 2 && r2 > 0.84) col = mixRgb(col, palette.frost, 0.52);

          c.beginPath();
          c.moveTo(px, py);
          c.lineTo(nx, ny);
          c.strokeStyle = rgba(col, layer.alpha);
          c.lineWidth = layer.lineWidth;
          c.stroke();
        }
      }
    });
  });

  return off;
};

export const createGarlandRenderer = () => {
  let garlandLayout;
  let width = 0;
  let height = 0;
  let time = 0;
  let placement = 'top';
  const pointer = { x: -999, y: -999, active: false };
  const SPRIG_SPRITES = Array.from({ length: SPRIG_VARIANTS }, (_, v) => ({
    live: createSpruceSprigSprite(v, true),
    rest: createSpruceSprigSprite(v, false),
  }));

  /** Частицы фоновой золотой пыльцы и лёгкого снега */
  const SPARKLE_COUNT = 34;
  const sparkles = Array.from({ length: SPARKLE_COUNT }, (_, i) => ({
    x: hash(i * 3.1),
    y: hash(i * 7.3),
    r: 0.75 + hash(i * 11.7) * 1.5,
    speedY: 0.05 + hash(i * 5.9) * 0.11,
    driftAmp: 5 + hash(i * 13.3) * 9,
    driftFreq: 0.6 + hash(i * 17.1) * 1.0,
    phaseOffset: hash(i * 19.7) * Math.PI * 2,
    isGold: hash(i * 23.3) > 0.42,
  }));

  /** Генерирует устойчивую раскладку еловых лап, шаров, бус и лампочек */
  const buildGarlandLayout = (width, height, positionMode) => {
    const boughs = [];
    const baubles = [];
    const pendants = [];
    const lights = [];
    const beadLoops = [];

    const scaleH = Math.max(0.76, Math.min(1.22, height / 112));
    const inZone = (x) => {
      if (positionMode !== 'edges') return true;
      const edgeSpan = Math.min(310, width * 0.34);
      return x <= edgeSpan || x >= width - edgeSpan;
    };

    // 1. Пышные перекрывающиеся еловые лапы вдоль верхней кромки
    const spacing = 34;
    const count = Math.ceil(width / spacing) + 3;
    for (let i = -1; i <= count; i++) {
      const baseX = i * spacing + (hash(i * 11.3) - 0.5) * 14;
      if (!inZone(baseX)) continue;

      const dir = i % 2 === 0 ? 1 : -1;
      boughs.push({
        x: baseX,
        y: -6 + hash(i * 5.7) * 12,
        angle:
          (dir > 0 ? 0.24 : Math.PI - 0.24) + (hash(i * 17.1) - 0.5) * 0.38,
        scale: (0.78 + hash(i * 19.3) * 0.34) * scaleH,
        flipY: hash(i * 29.1) > 0.5 ? -1 : 1,
        variant: Math.floor(hash(i * 31.7) * SPRIG_VARIANTS),
        swaySeed: i * 0.9,
        swayAmp: 0.025 + hash(i * 7.1) * 0.02,
        swingAngle: 0,
        swingVel: 0,
      });

      boughs.push({
        x: baseX + spacing * 0.45,
        y: -10 + hash(i * 41.3) * 8,
        angle:
          (dir < 0 ? 0.36 : Math.PI - 0.36) + (hash(i * 47.9) - 0.5) * 0.32,
        scale: (0.68 + hash(i * 53.1) * 0.28) * scaleH,
        flipY: hash(i * 59.3) > 0.5 ? -1 : 1,
        variant: Math.floor(hash(i * 61.7) * SPRIG_VARIANTS),
        swaySeed: i * 1.4 + 2,
        swayAmp: 0.02 + hash(i * 67.3) * 0.018,
        swingAngle: 0,
        swingVel: 0,
      });
    }

    // 2. Тонкие провисающие золотые бусы (фестоны)
    const loopSpan = 135;
    const loopCount = Math.ceil(width / loopSpan);
    for (let i = 0; i < loopCount; i++) {
      const x0 = i * loopSpan;
      const x1 = (i + 1) * loopSpan;
      if (!inZone((x0 + x1) * 0.5)) continue;
      beadLoops.push({
        x0,
        x1,
        y0: (24 + hash(i * 13.1) * 8) * scaleH,
        y1: (24 + hash((i + 1) * 13.1) * 8) * scaleH,
        sag: (22 + hash(i * 21.7) * 14) * scaleH,
        seed: i * 1.7,
        swayOffset: 0,
        swayVel: 0,
      });
    }

    // 3. Свисающие золотые цепочки с бусинами и звёздочками
    const pendantStep = 92;
    const pendantCount = Math.floor(width / pendantStep);
    for (let i = 0; i <= pendantCount; i++) {
      const px = 38 + i * pendantStep + (hash(i * 71.3) - 0.5) * 34;
      if (px < 18 || px > width - 18 || !inZone(px)) continue;
      pendants.push({
        x: px,
        y: (18 + hash(i * 73.9) * 10) * scaleH,
        len: (28 + hash(i * 79.1) * 30) * scaleH,
        hasStar: hash(i * 83.7) > 0.45,
        seed: i * 2.1,
        swingAngle: 0,
        swingVel: 0,
      });
    }

    // 4. Глянцевые шары (крупные в хвое + подвесные на ниточках)
    const themeOrder = ['gold', 'ruby', 'pearl', 'gold', 'ruby'];
    const baubleStep = 64;
    const baubleCount = Math.floor(width / baubleStep);
    for (let i = 0; i <= baubleCount; i++) {
      const bx = 26 + i * baubleStep + (hash(i * 97.1) - 0.5) * 24;
      if (bx < 16 || bx > width - 16 || !inZone(bx)) continue;

      const isHanging = hash(i * 101.3) > 0.58;
      const radius =
        (isHanging
          ? 7.5 + hash(i * 103.7) * 4.5
          : 8.5 + hash(i * 107.1) * 5.8) * scaleH;
      const theme =
        themeOrder[(i + Math.floor(hash(i * 109.9) * 2)) % themeOrder.length];

      baubles.push({
        x: bx,
        anchorY:
          (isHanging ? 18 + hash(i * 113.3) * 8 : 14 + hash(i * 113.3) * 16) *
          scaleH,
        stringLen: isHanging ? (18 + hash(i * 127.7) * 24) * scaleH : 0,
        radius,
        theme,
        seed: i * 1.85,
        swingAngle: 0,
        swingVel: 0,
      });

      // Маленький шар-спутник рядом
      if (hash(i * 131.9) > 0.55) {
        const offsetDir = hash(i * 137.3) > 0.5 ? 1 : -1;
        baubles.push({
          x: bx + offsetDir * (radius * 1.15 + 4),
          anchorY: (16 + hash(i * 139.1) * 14) * scaleH,
          stringLen: 0,
          radius: (4.8 + hash(i * 149.3) * 2.6) * scaleH,
          theme: theme === 'ruby' ? 'gold' : 'ruby',
          seed: i * 2.7 + 1,
          swingAngle: 0,
          swingVel: 0,
        });
      }
    }

    // 5. Лампочки гирлянды, переплетающие хвою
    const lightStep = 28;
    const lightCount = Math.floor(width / lightStep);
    let idx = 0;
    for (let i = 0; i <= lightCount; i++) {
      const lx = 14 + i * lightStep + (hash(i * 151.7) - 0.5) * 12;
      if (lx < 8 || lx > width - 8 || !inZone(lx)) continue;
      const waveY = 14 + Math.sin(i * 0.85) * 10 + hash(i * 157.3) * 12;
      lights.push({
        x: lx,
        y: waveY * scaleH,
        angle: (hash(i * 163.1) - 0.5) * 0.9,
        index: idx,
        phaseOffset: hash(i * 167.9) * Math.PI * 2,
        speed: 1.6 + hash(i * 173.3) * 2.0,
        colorIdx: idx % MULTICOLOR_BULBS.length,
      });
      idx++;
    }

    return { boughs, baubles, pendants, lights, beadLoops, scaleH };
  };

  /** Вычисляет яркость лампочки (0..1) в зависимости от режима гирлянды */
  const getBulbIntensity = (light, garlandTime, mode) => {
    switch (mode) {
      case 'alternate': {
        const group = light.index % 2 === 0 ? 0 : Math.PI;
        const wave = Math.sin(garlandTime * 3.2 + group);
        return 0.12 + 0.88 * Math.pow(Math.max(0, (wave + 1) * 0.5), 1.7);
      }
      case 'twinkle': {
        const s1 = Math.sin(
          garlandTime * light.speed * 1.45 + light.phaseOffset
        );
        const s2 = Math.sin(
          garlandTime * light.speed * 0.73 + light.phaseOffset * 1.9
        );
        const v = (s1 * 0.65 + s2 * 0.35 + 1) * 0.5;
        return 0.1 + 0.9 * Math.pow(v, 2.2);
      }
      case 'breathe': {
        const breath = (Math.sin(garlandTime * 1.7) + 1) * 0.5;
        const shimmer =
          0.88 + 0.12 * Math.sin(garlandTime * 3.1 + light.phaseOffset);
        return (0.16 + 0.84 * Math.pow(breath, 1.4)) * shimmer;
      }
      case 'wave':
      default: {
        const w = (Math.sin(light.index * 0.52 - garlandTime * 3.4) + 1) * 0.5;
        const glint =
          (Math.sin(light.index * 1.1 + garlandTime * 1.6) + 1) * 0.5;
        return 0.14 + 0.86 * Math.pow(w * 0.82 + glint * 0.18, 1.65);
      }
    }
  };

  /** Рисует провод и каплевидные лампочки гирлянды со свечением и реакцией на мышь */
  const drawWarmFairyLights = (
    ctx,
    lights,
    phase,
    garlandTime,
    liveness,
    garlandMode,
    multiColor
  ) => {
    if (lights.length === 0) return;

    // Тонкий провод гирлянды между соседними лампочками
    ctx.save();
    ctx.strokeStyle = rgba(mixRgb([72, 76, 84], [46, 56, 42], liveness), 0.55);
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let i = 0; i < lights.length; i++) {
      const l = lights[i];
      const prev = lights[i - 1];
      if (i === 0 || (prev && Math.abs(l.x - prev.x) > 120)) {
        ctx.moveTo(l.x, l.y);
      } else {
        const mx = (prev.x + l.x) * 0.5;
        const my = (prev.y + l.y) * 0.5 + 5;
        ctx.quadraticCurveTo(mx, my, l.x, l.y);
      }
    }
    ctx.stroke();

    // Сами лампочки + мягкое свечение
    for (const l of lights) {
      let intensity = getBulbIntensity(l, garlandTime, garlandMode);

      // Реакция на курсор: ближайшие к мышке огоньки ярко разгораются
      if (pointer.active) {
        const dx = l.x - pointer.x;
        const dy = l.y - pointer.y;
        const dist = Math.hypot(dx, dy);
        if (dist < 115) {
          const boost = Math.pow(1 - dist / 115, 1.6);
          intensity = Math.min(1, intensity + boost * 0.78);
        }
      }

      const power = liveness * intensity;
      const baseCol = multiColor
        ? MULTICOLOR_BULBS[l.colorIdx]
        : [255, 206, 108];
      const hotCore = multiColor
        ? mixRgb(baseCol, [255, 255, 255], 0.72)
        : [255, 250, 224];
      const restGlass = [110, 114, 122];

      // Ореол свечения (additive)
      if (power > 0.04) {
        ctx.save();
        ctx.globalCompositeOperation = 'lighter';
        const haloR = 11 + power * 18;
        const glow = ctx.createRadialGradient(l.x, l.y, 0.5, l.x, l.y, haloR);
        glow.addColorStop(0, rgba(hotCore, 0.72 * power));
        glow.addColorStop(0.35, rgba(baseCol, 0.36 * power));
        glow.addColorStop(1, rgba(baseCol, 0));
        ctx.fillStyle = glow;
        ctx.beginPath();
        ctx.arc(l.x, l.y, haloR, 0, Math.PI * 2);
        ctx.fill();

        // Звёздный блик на пике яркости
        if (power > 0.58) {
          const rayLen = (power - 0.58) * 26;
          ctx.strokeStyle = rgba(hotCore, (power - 0.58) * 1.45);
          ctx.lineWidth = 0.9;
          ctx.beginPath();
          ctx.moveTo(l.x - rayLen, l.y);
          ctx.lineTo(l.x + rayLen, l.y);
          ctx.moveTo(l.x, l.y - rayLen);
          ctx.lineTo(l.x, l.y + rayLen);
          ctx.stroke();
        }
        ctx.restore();
      }

      // Стеклянная капелька лампочки
      ctx.save();
      ctx.translate(l.x, l.y);
      ctx.rotate(l.angle + Math.sin(phase * 0.8 + l.phaseOffset) * 0.08);
      ctx.fillStyle = rgba(
        mixRgb(restGlass, hotCore, power),
        0.72 + 0.28 * power
      );
      ctx.beginPath();
      ctx.ellipse(
        0,
        0,
        1.9 + power * 0.6,
        3.2 + power * 0.7,
        0,
        0,
        Math.PI * 2
      );
      ctx.fill();
      ctx.restore();
    }

    ctx.restore();
  };

  /** Рисует объёмный глянцевый ёлочный шар с колпачком и бликом */
  const drawBauble = (ctx, bauble, phase, liveness) => {
    const palette = BAUBLE_THEMES[bauble.theme];
    const dark = mixRgb(palette.rest.dark, palette.live.dark, liveness);
    const mid = mixRgb(palette.rest.mid, palette.live.mid, liveness);
    const light = mixRgb(palette.rest.light, palette.live.light, liveness);
    const rim = mixRgb(palette.rest.rim, palette.live.rim, liveness);
    const goldCap = mixRgb([124, 128, 136], [234, 196, 108], liveness);

    const r = bauble.radius;
    const baseSwing =
      bauble.stringLen > 0
        ? Math.sin(phase * 1.1 + bauble.seed) * 0.065
        : Math.sin(phase * 0.8 + bauble.seed) * 0.015;
    const swing = baseSwing + (bauble.swingAngle || 0);

    ctx.save();
    ctx.translate(bauble.x, bauble.anchorY);
    ctx.rotate(swing);

    // Тонкая золотая ниточка, если шар подвесной
    if (bauble.stringLen > 0) {
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.lineTo(0, bauble.stringLen);
      ctx.strokeStyle = rgba(goldCap, 0.55);
      ctx.lineWidth = 0.85;
      ctx.stroke();
    }

    const cy = bauble.stringLen + r;

    // Лёгкая тень под шаром для глубины
    ctx.beginPath();
    ctx.arc(1.5, cy + 2, r * 1.02, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(0, 0, 0, 0.34)';
    ctx.fill();

    // Металлический колпачок
    ctx.fillStyle = rgba(goldCap, 0.92);
    ctx.fillRect(-r * 0.24, cy - r - r * 0.18, r * 0.48, r * 0.24);

    // Объёмный градиент сферы
    const grad = ctx.createRadialGradient(
      -r * 0.32,
      cy - r * 0.34,
      r * 0.08,
      0,
      cy,
      r
    );
    grad.addColorStop(0, rgba(light, 1));
    grad.addColorStop(0.38, rgba(mid, 1));
    grad.addColorStop(0.84, rgba(dark, 1));
    grad.addColorStop(1, rgba(rim, 0.88));

    ctx.beginPath();
    ctx.arc(0, cy, r, 0, Math.PI * 2);
    ctx.fillStyle = grad;
    ctx.fill();

    // Глянцевый блик
    ctx.beginPath();
    ctx.ellipse(
      -r * 0.32,
      cy - r * 0.34,
      r * 0.24,
      r * 0.14,
      -0.65,
      0,
      Math.PI * 2
    );
    ctx.fillStyle = rgba([255, 255, 255], 0.45 + 0.32 * liveness);
    ctx.fill();

    ctx.restore();
  };

  /** Рисует ажурную 4-лучевую новогоднюю звёздочку */
  const drawFiligreeStar = (ctx, x, y, size, color, alpha) => {
    ctx.save();
    ctx.translate(x, y);
    ctx.strokeStyle = rgba(color, alpha);
    ctx.fillStyle = rgba(color, alpha * 0.85);
    ctx.lineWidth = 0.9;

    // Основной 4-лучевой ромб
    ctx.beginPath();
    for (let i = 0; i < 8; i++) {
      const ang = (i * Math.PI) / 4;
      const rad = i % 2 === 0 ? size : size * 0.24;
      const px = Math.cos(ang) * rad;
      const py = Math.sin(ang) * rad;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
    ctx.fill();

    // Диагональные тонкие лучики
    const diag = size * 0.58;
    ctx.beginPath();
    ctx.moveTo(-diag, -diag);
    ctx.lineTo(diag, diag);
    ctx.moveTo(diag, -diag);
    ctx.lineTo(-diag, diag);
    ctx.stroke();

    ctx.restore();
  };

  /** Рисует золотые фестоны бус и свисающие цепочки со звёздочками */
  const drawPendantsAndLoops = (ctx, layout, phase, liveness) => {
    const gold = mixRgb([148, 152, 160], [240, 204, 118], liveness);
    const brightGold = mixRgb([196, 200, 208], [255, 236, 174], liveness);

    // 1. Провисающие нити золотых бус (фестоны)
    for (const loop of layout.beadLoops) {
      const mx = (loop.x0 + loop.x1) * 0.5;
      const sway =
        Math.sin(phase * 0.9 + loop.seed) * 1.8 + (loop.swayOffset || 0);
      const my = Math.max(loop.y0, loop.y1) + loop.sag + sway;

      ctx.beginPath();
      ctx.moveTo(loop.x0, loop.y0);
      ctx.quadraticCurveTo(mx, my, loop.x1, loop.y1);
      ctx.strokeStyle = rgba(gold, 0.28 + 0.16 * liveness);
      ctx.lineWidth = 0.7;
      ctx.stroke();

      const beads = 15;
      for (let i = 1; i < beads; i++) {
        const t = i / beads;
        const inv = 1 - t;
        const bx = inv * inv * loop.x0 + 2 * inv * t * mx + t * t * loop.x1;
        const by = inv * inv * loop.y0 + 2 * inv * t * my + t * t * loop.y1;
        const r = 1.15 + Math.sin(t * Math.PI) * 0.85;
        ctx.beginPath();
        ctx.arc(bx, by, r, 0, Math.PI * 2);
        ctx.fillStyle = rgba(
          i % 3 === 0 ? brightGold : gold,
          0.55 + 0.3 * liveness
        );
        ctx.fill();
      }
    }

    // 2. Свисающие вертикальные цепочки с бусинами и ажурными звёздочками
    for (const p of layout.pendants) {
      const swing =
        Math.sin(phase * 1.1 + p.seed) * 0.055 + (p.swingAngle || 0);

      ctx.save();
      ctx.translate(p.x, p.y);
      ctx.rotate(swing);

      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.lineTo(0, p.len);
      ctx.strokeStyle = rgba(gold, 0.38 + 0.2 * liveness);
      ctx.lineWidth = 0.75;
      ctx.stroke();

      const beadCount = Math.max(3, Math.floor(p.len / 7.5));
      for (let i = 1; i <= beadCount; i++) {
        const by = (i / (beadCount + 0.5)) * p.len;
        const r = i === beadCount && !p.hasStar ? 2.6 : 1.15 + (i % 2) * 0.45;
        ctx.beginPath();
        ctx.arc(0, by, r, 0, Math.PI * 2);
        ctx.fillStyle = rgba(
          i % 2 === 0 ? brightGold : gold,
          0.65 + 0.28 * liveness
        );
        ctx.fill();
      }

      if (p.hasStar) {
        drawFiligreeStar(
          ctx,
          0,
          p.len + 4,
          6.2 * layout.scaleH,
          brightGold,
          0.68 + 0.28 * liveness
        );
      }

      ctx.restore();
    }
  };

  /** Рисует фоновую золотую пыльцу и снежинки */
  const drawSparkles = (ctx, width, height, phase, liveness) => {
    ctx.save();
    for (const s of sparkles) {
      const yNorm = (s.y + phase * s.speedY) % 1;
      const px =
        s.x * width +
        Math.sin(phase * s.driftFreq + s.phaseOffset) * s.driftAmp;
      const py = yNorm * height;
      const twinkle = 0.45 + 0.55 * Math.sin(phase * 2.4 + s.phaseOffset);
      const col = s.isGold
        ? mixRgb([200, 206, 218], [255, 224, 134], liveness)
        : [224, 238, 255];
      const alpha = (0.14 + 0.32 * liveness) * twinkle * (1 - yNorm * 0.45);

      ctx.beginPath();
      ctx.arc(px, py, s.r, 0, Math.PI * 2);
      ctx.fillStyle = rgba(col, alpha);
      ctx.fill();
    }
    ctx.restore();
  };

  /** Главная функция отрисовки новогодней шапки */
  const drawHolidayGarland = (
    ctx,
    width,
    height,
    phase,
    garlandTime,
    liveness,
    opacity,
    options
  ) => {
    if (opacity <= 0.01 || !garlandLayout) return;

    const layout = garlandLayout;
    ctx.save();
    ctx.globalAlpha = opacity;

    // 1. Фоновые снежинки и золотая пыльца
    if (options.showSnow) {
      drawSparkles(ctx, width, height, phase, liveness);
    }

    // 2. Бусы и подвески (за шарами, но видны из-под хвои)
    if (options.decorStyle === 'ornate') {
      drawPendantsAndLoops(ctx, layout, phase, liveness);
    }

    // 3. Пышные еловые лапы (плавный переход от серебристой хвои к глубокому зелёному)
    for (const b of layout.boughs) {
      const sway =
        Math.sin(phase * 0.85 + b.swaySeed) * b.swayAmp + (b.swingAngle || 0);
      const pair = SPRIG_SPRITES[b.variant];

      ctx.save();
      ctx.translate(b.x, b.y);
      ctx.rotate(b.angle + sway);
      ctx.scale(b.scale, b.scale * b.flipY);

      if (liveness < 0.99) {
        ctx.globalAlpha = opacity * (1 - liveness);
        ctx.drawImage(pair.rest, -12, -SPRIG_H * 0.5);
      }
      if (liveness > 0.01) {
        ctx.globalAlpha = opacity * liveness;
        ctx.drawImage(pair.live, -12, -SPRIG_H * 0.5);
      }
      ctx.restore();
    }

    ctx.globalAlpha = opacity;

    // 4. Глянцевые шары поверх хвои
    if (options.decorStyle === 'ornate') {
      for (const bauble of layout.baubles) {
        drawBauble(ctx, bauble, phase, liveness);
      }
    }

    // 5. Работающая гирлянда прямо в хвое
    drawWarmFairyLights(
      ctx,
      layout.lights,
      phase,
      garlandTime,
      liveness,
      options.garlandMode,
      options.multiColor
    );

    // 6. Магические искры, разлетающиеся от курсора

    ctx.restore();
  };

  // 5. ИНТЕРАКТИВНАЯ ФИЗИКА МЫШИ (РАСКАЧИВАНИЕ И ИСКРЫ)

  const applyPointerImpulse = (mx, my, vx, vy, isBurst = false) => {
    if (!garlandLayout) return;
    const clampedVx = Math.max(-28, Math.min(28, vx));
    const speed = Math.hypot(vx, vy);

    for (const bauble of garlandLayout.baubles) {
      const cy = bauble.anchorY + bauble.stringLen + bauble.radius;
      const dx = bauble.x - mx;
      const dy = cy - my;
      const dist = Math.hypot(dx, dy);
      const reach = bauble.radius + 78;
      if (dist < reach) {
        const factor = 1 - dist / reach;
        const strength = bauble.stringLen > 0 ? 0.14 : 0.045;
        const dir = isBurst ? (dx >= 0 ? -1 : 1) * 14 : -clampedVx;
        bauble.swingVel = Math.max(
          -7,
          Math.min(7, bauble.swingVel + dir * factor * strength)
        );
      }
    }

    for (const p of garlandLayout.pendants) {
      const py = p.y + p.len * 0.65;
      const dx = p.x - mx;
      const dy = py - my;
      const dist = Math.hypot(dx, dy);
      if (dist < 85) {
        const factor = 1 - dist / 85;
        const dir = isBurst ? (dx >= 0 ? -1 : 1) * 14 : -clampedVx;
        p.swingVel = Math.max(
          -7.5,
          Math.min(7.5, p.swingVel + dir * factor * 0.16)
        );
      }
    }

    for (const loop of garlandLayout.beadLoops) {
      const lx = (loop.x0 + loop.x1) * 0.5;
      const ly = Math.max(loop.y0, loop.y1) + loop.sag;
      const dist = Math.hypot(lx - mx, ly - my);
      if (dist < 110) {
        const factor = 1 - dist / 110;
        const push = isBurst
          ? 28
          : Math.min(26, speed * 0.8 + Math.abs(vy) * 0.6);
        loop.swayVel = Math.max(
          -45,
          Math.min(45, loop.swayVel + push * factor * 1.4)
        );
      }
    }

    for (const b of garlandLayout.boughs) {
      const dx = b.x - mx;
      const dy = b.y + 24 - my;
      const dist = Math.hypot(dx, dy);
      if (dist < 95) {
        const factor = 1 - dist / 95;
        const dir = isBurst ? (dx >= 0 ? 1 : -1) * 10 : clampedVx;
        b.swingVel = Math.max(
          -2.6,
          Math.min(2.6, b.swingVel + dir * factor * 0.028)
        );
      }
    }
  };

  /** Обновляет пружинно-маятниковую физику всех элементов и частиц шлейфа */
  const updatePointerPhysics = (dt) => {
    if (dt <= 0) return;

    if (garlandLayout) {
      for (const bauble of garlandLayout.baubles) {
        const stiffness = bauble.stringLen > 0 ? 22 : 42;
        const damping = bauble.stringLen > 0 ? 3.2 : 5.5;
        const accel =
          -stiffness * bauble.swingAngle - damping * bauble.swingVel;
        bauble.swingVel += accel * dt;
        bauble.swingAngle += bauble.swingVel * dt;
        bauble.swingAngle = Math.max(-0.65, Math.min(0.65, bauble.swingAngle));
      }

      for (const p of garlandLayout.pendants) {
        const accel = -18 * p.swingAngle - 2.6 * p.swingVel;
        p.swingVel += accel * dt;
        p.swingAngle += p.swingVel * dt;
        p.swingAngle = Math.max(-0.72, Math.min(0.72, p.swingAngle));
      }

      for (const loop of garlandLayout.beadLoops) {
        const accel = -26 * loop.swayOffset - 4.2 * loop.swayVel;
        loop.swayVel += accel * dt;
        loop.swayOffset += loop.swayVel * dt;
        loop.swayOffset = Math.max(-14, Math.min(18, loop.swayOffset));
      }

      for (const b of garlandLayout.boughs) {
        const accel = -32 * b.swingAngle - 5.2 * b.swingVel;
        b.swingVel += accel * dt;
        b.swingAngle += b.swingVel * dt;
        b.swingAngle = Math.max(-0.24, Math.min(0.24, b.swingAngle));
      }
    }
  };

  const resize = (nextWidth, nextHeight) => {
    width = nextWidth;
    height = nextHeight;
    garlandLayout = buildGarlandLayout(width, height, placement);
  };

  const clearPointer = () => {
    pointer.active = false;
  };

  const movePointer = (x, y, burst = false) => {
    const vx = pointer.active && !burst ? x - pointer.x : 0;
    const vy = pointer.active && !burst ? y - pointer.y : 0;
    pointer.x = x;
    pointer.y = y;
    pointer.active = true;
    applyPointerImpulse(x, y, vx, vy, burst);
  };

  const draw = (context, seconds, reducedMotion, options) => {
    const nextPlacement = options.edgesOnly ? 'edges' : 'top';
    if (placement !== nextPlacement) {
      placement = nextPlacement;
      resize(width, height);
    }

    if (!reducedMotion) {
      time += seconds;
      updatePointerPhysics(seconds);
    }

    const animationTime = reducedMotion ? 0 : time;
    drawHolidayGarland(
      context,
      width,
      height,
      animationTime * 0.55,
      animationTime,
      1,
      1,
      {
        garlandMode: options.lightMode,
        decorStyle: options.ornaments ? 'ornate' : 'lights',
        showSnow: options.snow,
        multiColor: options.coloredLights,
      }
    );
  };

  return { resize, clearPointer, movePointer, draw };
};

export const createHolidayDust = () => {
  const magicDust = [];
  const spawnMagicDust = (x, y, count, burstSpeed = 1) => {
    for (let i = 0; i < count; i++) {
      if (magicDust.length > 75) magicDust.shift();
      const angle = Math.random() * Math.PI * 2;
      const speed = (14 + Math.random() * 34) * burstSpeed;
      magicDust.push({
        x: x + (Math.random() - 0.5) * 10,
        y: y + (Math.random() - 0.5) * 10,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed * 0.65 + 12,
        life: 1,
        decay: 1.1 + Math.random() * 0.9,
        r: 1.0 + Math.random() * 1.8,
        isGold: Math.random() > 0.3,
      });
    }
  };

  /** Передаёт физический импульс веткам, шарам, бусам и подвескам рядом с курсором */

  const step = (dt) => {
    for (let i = magicDust.length - 1; i >= 0; i--) {
      const d = magicDust[i];
      d.x += d.vx * dt;
      d.y += d.vy * dt;
      d.vx *= 1 - 2.4 * dt;
      d.vy += 24 * dt;
      d.life -= d.decay * dt;
      if (d.life <= 0) {
        magicDust.splice(i, 1);
      }
    }
    return magicDust.length > 0;
  };
  const drawMagicDust = (ctx, liveness) => {
    if (magicDust.length === 0) return;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const d of magicDust) {
      const col = d.isGold
        ? mixRgb([214, 220, 232], [255, 224, 128], liveness)
        : [232, 244, 255];
      const alpha = Math.max(0, d.life) * (0.35 + 0.55 * liveness);
      ctx.beginPath();
      ctx.arc(d.x, d.y, d.r * (0.4 + 0.6 * d.life), 0, Math.PI * 2);
      ctx.fillStyle = rgba(col, alpha);
      ctx.fill();
    }
    ctx.restore();
  };

  // 6. ЦИКЛ АНИМАЦИИ, RESIZE И УПРАВЛЕНИЕ ПЕРЕКЛЮЧАТЕЛЯМИ

  const draw = (context) => {
    drawMagicDust(context, 1);
  };

  const reset = () => {
    magicDust.length = 0;
  };

  return { spawn: spawnMagicDust, step, draw, reset };
};
