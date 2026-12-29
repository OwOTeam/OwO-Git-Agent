export type Sky = 'dawn' | 'day' | 'dusk' | 'night';

/** Everything that the time of the day changes. */
export interface Light {
  top: string; mid: string; low: string; glow: string;
  /** Where the sun or the moon stands, seen from the office. The light in the scene comes from there, too. */
  from: [number, number, number];
  disc: number; halo: number; stars: number;
  fog: string; dome: string; ground: string; fill: number;
  sun: string; strong: number; lamp: number;
  cloud: { sun: number; above: string; below: string; cover: number };
  /** What the camera flies through between two screens. */
  mist: string;
}

export const LIGHTS: Record<Sky, Light> = {
  dawn: {
    top: '#7fa3d6', mid: '#c3d2ea', low: '#f4dccd', glow: '#ffd9b8', from: [-13, 5.5, -9], disc: 1.5, halo: 0.5, stars: 0,
    fog: '#e6dfe2', dome: '#eef2fb', ground: '#cfc4c2', fill: 1.75, sun: '#ffd8bd', strong: 1.9, lamp: 0,
    cloud: { sun: 0.95, above: '#8ea3cb', below: '#767f9f', cover: 0.62 }, mist: '#efeaec',
  },
  day: {
    top: '#2f6fc9', mid: '#79abe8', low: '#c3dbf5', glow: '#ffffff', from: [-12, 8, -4], disc: 0, halo: 0, stars: 0,
    fog: '#b9d3f1', dome: '#ffffff', ground: '#c3cbd8', fill: 1.7, sun: '#fff6e8', strong: 2.3, lamp: 0,
    cloud: { sun: 1.28, above: '#7fa6da', below: '#5d7bab', cover: 0.62 }, mist: '#eff4fb',
  },
  dusk: {
    top: '#20283c', mid: '#4a5475', low: '#c08d84', glow: '#ffb27c', from: [14, 3.6, -13], disc: 1.8, halo: 0.75, stars: 0.3,
    fog: '#7a6b7c', dome: '#c9cfe4', ground: '#4a4450', fill: 1.5, sun: '#ffb489', strong: 1.7, lamp: 24,
    cloud: { sun: 0.95, above: '#4a5578', below: '#2f3348', cover: 0.62 }, mist: '#6f6a80',
  },
  night: {
    top: '#10131d', mid: '#1d2437', low: '#35435f', glow: '#dfe9ff', from: [12, 10, -12], disc: 1.1, halo: 0.13, stars: 1,
    fog: '#2b3449', dome: '#c3cde2', ground: '#343a48', fill: 1.5, sun: '#c3d5ff', strong: 1.7, lamp: 26,
    cloud: { sun: 0.34, above: '#28334d', below: '#141926', cover: 0.62 }, mist: '#3d475f',
  },
};
