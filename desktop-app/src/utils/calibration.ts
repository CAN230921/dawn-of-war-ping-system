import type { CalibrationConfig } from '../types';

export function createPresetCalibration(
  preset: '1080p' | '1440p' | '4k' | 'diamond',
): CalibrationConfig {
  if (preset === '1440p') {
    return {
      presetName: '2K 标准',
      screenWidth: 2560,
      screenHeight: 1440,
      viewport: [
        { x: 0, y: 0 },
        { x: 2560, y: 0 },
        { x: 2560, y: 1440 },
        { x: 0, y: 1440 },
      ],
      minimap: [
        { x: 32, y: 1056 },
        { x: 384, y: 1056 },
        { x: 384, y: 1408 },
        { x: 32, y: 1408 },
      ],
      footprint: [
        { x: 148, y: 1170 },
        { x: 268, y: 1170 },
        { x: 250, y: 1255 },
        { x: 166, y: 1255 },
      ],
      footprintValid: true,
    };
  }
  if (preset === '4k') {
    return {
      presetName: '4K 标准',
      screenWidth: 3840,
      screenHeight: 2160,
      viewport: [
        { x: 0, y: 0 },
        { x: 3840, y: 0 },
        { x: 3840, y: 2160 },
        { x: 0, y: 2160 },
      ],
      minimap: [
        { x: 48, y: 1584 },
        { x: 576, y: 1584 },
        { x: 576, y: 2112 },
        { x: 48, y: 2112 },
      ],
      footprint: [
        { x: 222, y: 1755 },
        { x: 402, y: 1755 },
        { x: 375, y: 1882 },
        { x: 249, y: 1882 },
      ],
      footprintValid: true,
    };
  }
  if (preset === 'diamond') {
    return {
      presetName: '1080p 菱形',
      screenWidth: 1920,
      screenHeight: 1080,
      viewport: [
        { x: 0, y: 0 },
        { x: 1920, y: 0 },
        { x: 1920, y: 1080 },
        { x: 0, y: 1080 },
      ],
      minimap: [
        { x: 160, y: 770 },
        { x: 295, y: 905 },
        { x: 160, y: 1040 },
        { x: 25, y: 905 },
      ],
      footprint: [
        { x: 120, y: 865 },
        { x: 205, y: 865 },
        { x: 192, y: 925 },
        { x: 133, y: 925 },
      ],
      footprintValid: true,
    };
  }
  return {
    presetName: '1080p 标准',
    screenWidth: 1920,
    screenHeight: 1080,
    viewport: [
      { x: 0, y: 0 },
      { x: 1920, y: 0 },
      { x: 1920, y: 1080 },
      { x: 0, y: 1080 },
    ],
    minimap: [
      { x: 24, y: 792 },
      { x: 288, y: 792 },
      { x: 288, y: 1056 },
      { x: 24, y: 1056 },
    ],
    footprint: [
      { x: 110, y: 880 },
      { x: 202, y: 880 },
      { x: 188, y: 944 },
      { x: 124, y: 944 },
    ],
    footprintValid: true,
  };
}
