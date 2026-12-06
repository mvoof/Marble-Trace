const PALETTES = [
  {
    id: 'warm',
    colors: [
      { r: 255, g: 222, b: 145 },
      { r: 255, g: 204, b: 112 },
      { r: 255, g: 236, b: 179 },
      { r: 255, g: 192, b: 96 },
    ],
  },
  {
    id: 'gold',
    colors: [
      { r: 255, g: 244, b: 214 },
      { r: 251, g: 191, b: 75 },
      { r: 255, g: 210, b: 120 },
    ],
  },
  {
    id: 'ice',
    colors: [
      { r: 235, g: 248, b: 255 },
      { r: 176, g: 224, b: 255 },
      { r: 125, g: 198, b: 255 },
      { r: 255, g: 255, b: 255 },
    ],
  },
  {
    id: 'multi',
    colors: [
      { r: 255, g: 107, b: 107 },
      { r: 255, g: 209, b: 102 },
      { r: 74, g: 222, b: 128 },
      { r: 56, g: 189, b: 248 },
      { r: 232, g: 121, b: 249 },
    ],
  },
];

export const buildGarland = (garlandWidth, isMobile, baseMaxDrop) => {
  const pattern = [0.62, 0.95, 0.72, 1, 0.55, 0.88, 0.68, 0.98];
  const spacing = isMobile ? 34 : 42;
  const count = Math.max(8, Math.floor(garlandWidth / spacing));
  const marginX = (garlandWidth - (count - 1) * spacing) / 2;

  const strands = [];
  for (let index = 0; index < count; index++) {
    const x = marginX + index * spacing;
    const ratio = pattern[index % pattern.length];
    const jitter = ((index * 37) % 19) - 9;
    const length = Math.max(65, baseMaxDrop * ratio + jitter);

    const ledStep = isMobile ? 22 : 24;
    const leds = [];
    let dist = 16;
    let ledIndex = 0;

    while (dist <= length - 4) {
      const side = ledIndex % 2 === 0 ? -1 : 1;
      const stemLen = 4.2 + ((index * 7 + ledIndex * 13) % 4);
      leds.push({
        dist,
        side,
        stemLen,
        colorIdx: (index + ledIndex) % 12,
        phase: Math.random() * Math.PI * 2,
        twinkleSpeed: 1.4 + Math.random() * 2.2,
        sparkleOffset: Math.random() * 10,
        radius: 1.7 + (ledIndex % 3) * 0.25,
      });
      dist += ledStep + ((ledIndex * 5) % 4) - 1;
      ledIndex++;
    }

    strands.push({
      index: index,
      x,
      length,
      angle: 0,
      angularVelocity: 0,
      swayPhase: index * 0.55 + Math.random() * 0.6,
      swaySpeed: 0.75 + Math.random() * 0.45,
      leds,
    });
  }
  return strands;
};

const computeLedIntensity = (mode, strand, led, time) => {
  switch (mode) {
    case 'twinkle': {
      const wave = Math.sin(time * led.twinkleSpeed + led.phase);
      return 0.28 + 0.72 * Math.pow((wave + 1) * 0.5, 1.6);
    }
    case 'waterfall': {
      const flow = (time * 2.4 - led.dist / 78 + strand.index * 0.37) % 1;
      const wrapped = flow < 0 ? flow + 1 : flow;
      const drop = Math.pow(Math.max(0, 1 - wrapped * 1.45), 2.2);
      return 0.14 + 0.86 * drop;
    }
    case 'wave': {
      const wave = Math.sin(
        time * 2.2 - strand.index * 0.42 - led.dist * 0.012
      );
      return 0.2 + 0.8 * ((wave + 1) * 0.5);
    }
    case 'sparkle': {
      const first = Math.sin(time * 3.1 + led.phase + led.sparkleOffset);
      const second = Math.cos(time * 1.9 - led.phase * 1.3);
      const peak = Math.max(0, first * second);
      return 0.15 + 0.85 * Math.pow(peak, 3.2);
    }
    case 'chase': {
      const group = Math.floor(time * 3.2) % 4;
      const active = strand.index % 4 === group;
      const pulse = 0.65 + 0.35 * Math.sin(time * 6 + led.dist * 0.04);
      return active ? pulse : 0.14;
    }
    case 'steady':
    default: {
      return 0.88 + 0.12 * Math.sin(time * 1.1 + led.phase);
    }
  }
};

export const renderGarland = (
  context,
  strands,
  garlandWidth,
  { elapsed, animTime, pointer, mode, colorId, brightness, isDark }
) => {
  const palette = PALETTES.find((entry) => entry.id === colorId).colors;
  const wireColor = isDark
    ? 'rgba(203, 213, 225, 0.26)'
    : 'rgba(100, 116, 139, 0.38)';
  const mainWireColor = isDark
    ? 'rgba(148, 163, 184, 0.42)'
    : 'rgba(71, 85, 105, 0.48)';

  context.save();
  context.beginPath();
  context.moveTo(0, 3);
  for (let index = 0; index < strands.length; index++) {
    const strand = strands[index];
    const prevX = index === 0 ? 0 : strands[index - 1].x;
    const midX = (prevX + strand.x) * 0.5;
    context.quadraticCurveTo(midX, 6, strand.x, 3);
  }
  context.lineTo(garlandWidth, 3);
  context.strokeStyle = mainWireColor;
  context.lineWidth = 1.4;
  context.stroke();
  context.restore();

  for (let index = 0; index < strands.length; index++) {
    const strand = strands[index];

    const wind =
      Math.sin(animTime * strand.swaySpeed + strand.swayPhase) * 0.028;
    const restoring = -9.5 * (strand.angle - wind);
    strand.angularVelocity += restoring * elapsed;

    if (pointer.y >= 0 && pointer.y <= strand.length + 35) {
      const distanceX = Math.abs(pointer.x - strand.x);
      if (distanceX < 52) {
        const influence = (1 - distanceX / 52) * 0.0085;
        strand.angularVelocity += pointer.vx * influence;
      }
    }

    strand.angularVelocity *= Math.pow(0.18, elapsed);
    strand.angle += strand.angularVelocity * elapsed;
    strand.angle = Math.max(-0.48, Math.min(0.48, strand.angle));

    const topX = strand.x;
    const topY = 3;
    const endX = topX + Math.sin(strand.angle) * strand.length;
    const endY = topY + Math.cos(strand.angle) * strand.length;
    const ctrlX = topX + Math.sin(strand.angle * 0.45) * (strand.length * 0.52);
    const ctrlY = topY + Math.cos(strand.angle * 0.45) * (strand.length * 0.52);

    context.beginPath();
    context.moveTo(topX, topY);
    context.quadraticCurveTo(ctrlX, ctrlY, endX, endY);
    context.strokeStyle = wireColor;
    context.lineWidth = 0.9;
    context.stroke();

    for (let ledIndex = 0; ledIndex < strand.leds.length; ledIndex++) {
      const led = strand.leds[ledIndex];
      const progress = led.dist / strand.length;
      const remaining = 1 - progress;

      const stemX =
        remaining * remaining * topX +
        2 * remaining * progress * ctrlX +
        progress * progress * endX;
      const stemY =
        remaining * remaining * topY +
        2 * remaining * progress * ctrlY +
        progress * progress * endY;

      const lightX = stemX + led.side * led.stemLen;
      const lightY = stemY + 1.5;

      context.beginPath();
      context.moveTo(stemX, stemY);
      context.lineTo(lightX, lightY);
      context.strokeStyle = wireColor;
      context.lineWidth = 0.7;
      context.stroke();

      const rawIntensity = computeLedIntensity(mode, strand, led, animTime);
      const intensity = Math.min(1.4, rawIntensity * brightness);
      const color = palette[led.colorIdx % palette.length];

      const glowRadius = (10 + led.radius * 4.5) * (0.65 + intensity * 0.55);
      const grad = context.createRadialGradient(
        lightX,
        lightY,
        0.3,
        lightX,
        lightY,
        glowRadius
      );
      const haloAlpha = Math.min(0.85, (isDark ? 0.55 : 0.42) * intensity);

      grad.addColorStop(
        0,
        `rgba(255, 255, 255, ${Math.min(1, 0.9 * intensity).toFixed(3)})`
      );
      grad.addColorStop(
        0.22,
        `rgba(${color.r}, ${color.g}, ${color.b}, ${haloAlpha.toFixed(3)})`
      );
      grad.addColorStop(
        0.58,
        `rgba(${color.r}, ${color.g}, ${color.b}, ${(haloAlpha * 0.28).toFixed(3)})`
      );
      grad.addColorStop(1, `rgba(${color.r}, ${color.g}, ${color.b}, 0)`);

      context.beginPath();
      context.arc(lightX, lightY, glowRadius, 0, Math.PI * 2);
      context.fillStyle = grad;
      context.fill();

      if (intensity > 0.78) {
        const flareLen = 5 + intensity * 4.5;
        const flareAlpha = Math.min(0.7, (intensity - 0.72) * 1.1);
        context.save();
        context.strokeStyle = `rgba(255, 255, 255, ${flareAlpha.toFixed(3)})`;
        context.lineWidth = 0.7;
        context.beginPath();
        context.moveTo(lightX - flareLen, lightY);
        context.lineTo(lightX + flareLen, lightY);
        context.moveTo(lightX, lightY - flareLen);
        context.lineTo(lightX, lightY + flareLen);
        context.stroke();
        context.restore();
      }

      context.beginPath();
      context.arc(
        lightX,
        lightY,
        led.radius * (0.85 + intensity * 0.2),
        0,
        Math.PI * 2
      );
      context.fillStyle = `rgba(255, 255, 255, ${Math.min(1, 0.7 + intensity * 0.3).toFixed(3)})`;
      context.fill();
    }
  }
};
