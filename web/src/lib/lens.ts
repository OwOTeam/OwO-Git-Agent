import { isLiquid } from './grow';
import { bend } from './glassShape';
import { onAppearance } from './appearance';
import { hasGraphics } from './graphics';

/**
 * The edge of glass bends what is behind it. Only Chromium can draw this, and
 * only a real graphics card is fast enough. Everywhere else `--lens` stays the
 * plain blur from `tokens.css`, which looks the same apart from the edge.
 */
const SVG = 'http://www.w3.org/2000/svg';
/** How far the bent edge pulls. */
const PULL = 64;

let defs: SVGDefsElement | null = null;
let can: boolean | null = null;
const canBend = () => (can ??= CSS.supports('backdrop-filter', 'url(#a)') && 'chrome' in window && hasGraphics());

function map(width: number, height: number, radius: number): string {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const pen = canvas.getContext('2d')!;
  const picture = pen.createImageData(width, height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const [toX, toY] = bend(x + 0.5, y + 0.5, width, height, radius);
      picture.data.set([128 + toX * 127, 128 + toY * 127, 128, 255], (y * width + x) * 4);
    }
  }
  pen.putImageData(picture, 0, 0);
  return canvas.toDataURL();
}

function add(parent: Element, name: string, values: Record<string, string | number>) {
  const part = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(values)) part.setAttribute(key, String(value));
  parent.append(part);
  return part;
}

/** The numbers of the plain filter, so that both agree: blur, saturation and brightness. */
function numbers(plain: string) {
  const of = (name: string, otherwise: number) => Number(new RegExp(`${name}\\(([\\d.]+)`).exec(plain)?.[1] ?? otherwise);
  return { blur: of('blur', 20), saturate: of('saturate', 1), bright: of('brightness', 1) };
}

let count = 0;

/** The `ref` of a piece of glass that is small enough for a bent edge. */
export function lens(glass: HTMLElement | null) {
  if (!glass || !isLiquid() || !canBend()) return;
  let filter: SVGElement | null = null;
  let known = '';
  const draw = () => {
    const { offsetWidth: width, offsetHeight: height } = glass;
    glass.style.removeProperty('--lens');
    if (!width || !height || document.documentElement.dataset.glass === 'off') return;
    const plain = getComputedStyle(glass).getPropertyValue('--lens').trim();
    const radius = Math.min(parseFloat(getComputedStyle(glass).borderTopLeftRadius) || 0, width / 2, height / 2);
    const now = [width, height, radius, plain].join();
    if (now !== known) {
      known = now;
      filter?.remove();
      if (!defs) {
        const svg = add(document.body, 'svg', { width: 0, height: 0, 'aria-hidden': 'true', class: 'lenses' });
        defs = add(svg, 'defs', {}) as SVGDefsElement;
      }
      const all = { x: 0, y: 0, width, height };
      const { blur, saturate, bright } = numbers(plain);
      filter = add(defs, 'filter', { id: `lens-${++count}`, ...all, filterUnits: 'userSpaceOnUse', primitiveUnits: 'userSpaceOnUse', 'color-interpolation-filters': 'sRGB' }) as SVGElement;
      add(filter, 'feGaussianBlur', { in: 'SourceGraphic', stdDeviation: blur / 2, result: 'soft' });
      add(filter, 'feImage', { href: map(width, height, radius), ...all, preserveAspectRatio: 'none', result: 'map' });
      add(filter, 'feDisplacementMap', { in: 'soft', in2: 'map', scale: -PULL, xChannelSelector: 'R', yChannelSelector: 'G', result: 'bent' });
      const colour = add(filter, 'feColorMatrix', { in: 'bent', type: 'saturate', values: saturate });
      colour.setAttribute('result', 'rich');
      const light = add(filter, 'feComponentTransfer', { in: 'rich' });
      for (const channel of ['feFuncR', 'feFuncG', 'feFuncB']) add(light, channel, { type: 'linear', slope: bright });
    }
    glass.style.setProperty('--lens', `url(#${filter!.id})`);
  };
  const watch = new ResizeObserver(draw);
  watch.observe(glass);
  const stop = onAppearance(draw);
  return () => {
    watch.disconnect();
    stop();
    filter?.remove();
  };
}
