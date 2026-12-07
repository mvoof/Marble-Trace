import type { HolidayOptions } from '@entities/app-settings/header-appearance-preferences';

export const createGarlandRenderer: () => {
  resize: (width: number, height: number) => void;
  clearPointer: () => void;
  movePointer: (x: number, y: number, burst?: boolean) => void;
  draw: (
    context: CanvasRenderingContext2D,
    seconds: number,
    reducedMotion: boolean,
    options: HolidayOptions
  ) => void;
};

export const createHolidayDust: () => {
  spawn: (x: number, y: number, count: number, speedFactor: number) => void;
  step: (seconds: number) => boolean;
  draw: (context: CanvasRenderingContext2D) => void;
  reset: () => void;
};
