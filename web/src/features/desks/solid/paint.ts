import { CanvasTexture, Color, SRGBColorSpace } from 'three';

/** A picture for a state, as it is drawn everywhere else in the page. */
export type FindMark = (state: string) => SVGElement | null;

const SIDE = 128;

/** Draws one of the line icons. They come from the page, so both views have the same. */
export function drawMark(canvas: HTMLCanvasElement, mark: SVGElement | null, colour: string) {
  const pen = canvas.getContext('2d')!;
  pen.setTransform(1, 0, 0, 1, 0, 0);
  pen.clearRect(0, 0, SIDE, SIDE);
  if (!mark) return;
  pen.setTransform(SIDE / 24, 0, 0, SIDE / 24, 0, 0);
  pen.strokeStyle = colour;
  pen.lineWidth = 2.8;
  pen.lineCap = pen.lineJoin = 'round';
  for (const part of mark.children) {
    const number = (name: string) => Number(part.getAttribute(name));
    pen.beginPath();
    if (part.tagName === 'path') pen.stroke(new Path2D(part.getAttribute('d')!));
    else if (part.tagName === 'circle') pen.arc(number('cx'), number('cy'), number('r'), 0, 2 * Math.PI);
    else if (part.tagName === 'line') {
      pen.moveTo(number('x1'), number('y1'));
      pen.lineTo(number('x2'), number('y2'));
    }
    pen.stroke();
  }
}

/**
 * Only names of programs, and those that this one gives to the desks. What comes from a project or a conversation is
 * written by the page, not here. A long name gets smaller letters.
 */
export function drawWords(canvas: HTMLCanvasElement, words: string, colour: string, direction: 'ltr' | 'rtl' = 'ltr') {
  const pen = canvas.getContext('2d')!;
  pen.clearRect(0, 0, canvas.width, canvas.height);
  pen.direction = direction;
  const inSize = (size: number) => (pen.font = `600 ${size}px ${getComputedStyle(document.body).fontFamily}`);
  // As large as it can be with an accent above and a tail below.
  const size = canvas.height * 0.84;
  inSize(size);
  inSize(size * Math.min(1, (canvas.width * 0.98) / pen.measureText(words).width));
  pen.textAlign = 'center';
  pen.textBaseline = 'middle';
  pen.fillStyle = colour;
  pen.fillText(words, canvas.width / 2, canvas.height * 0.52, canvas.width);
}

/** Full in the middle and nothing at the edge: for light and for shadows on the floor. */
export function drawGlow(canvas: HTMLCanvasElement) {
  const pen = canvas.getContext('2d')!;
  const fade = pen.createRadialGradient(SIDE / 2, SIDE / 2, 0, SIDE / 2, SIDE / 2, SIDE / 2);
  fade.addColorStop(0, 'rgb(255 255 255 / 1)');
  fade.addColorStop(0.55, 'rgb(255 255 255 / .55)');
  fade.addColorStop(1, 'rgb(255 255 255 / 0)');
  pen.fillStyle = fade;
  pen.fillRect(0, 0, SIDE, SIDE);
}

/** One colour of the page. Everything that has it holds the same one, so it changes everywhere at once. */
export interface Tone {
  css: string;
  colour: Color;
}

/** The colours of the page, by the names of its variables. They are read again when the theme changes. */
export function makePaint(host: HTMLElement) {
  const probe = host.appendChild(document.createElement('i'));
  probe.hidden = true;
  const tones = new Map<string, Tone>();
  const textures: { made: CanvasTexture; draw: () => void }[] = [];

  /** As the browser works it out, also where colours are mixed. */
  const css = (name: string) => {
    probe.style.color = name;
    return getComputedStyle(probe).color;
  };
  const mix = (tone: Tone) => {
    const words = css(tone.css);
    const [red = 0, green = 0, blue = 0] = (words.match(/-?[\d.]+(?:e-?\d+)?/g) ?? []).map(Number);
    // `color(srgb 1 1 1)` for mixed colours, and `rgb(255, 255, 255)` for the others.
    const full = words.startsWith('color(') ? 1 : 255;
    tone.colour.setRGB(red / full, green / full, blue / full, SRGBColorSpace);
  };
  return {
    tone: (name: string): Tone => {
      let tone = tones.get(name);
      if (!tone) {
        tone = { css: name, colour: new Color() };
        mix(tone);
        tones.set(name, tone);
      }
      return tone;
    },
    texture: (width: number, height: number, draw: (canvas: HTMLCanvasElement, css: (name: string) => string) => void) => {
      const canvas = document.createElement('canvas');
      canvas.width = width;
      canvas.height = height;
      const made = new CanvasTexture(canvas);
      made.colorSpace = SRGBColorSpace;
      made.anisotropy = 8;
      const one = { made, draw: () => draw(canvas, css) };
      one.draw();
      textures.push(one);
      return made;
    },
    repaint: () => {
      for (const tone of tones.values()) mix(tone);
      for (const { made, draw } of textures) {
        draw();
        made.needsUpdate = true;
      }
    },
    release: () => {
      for (const { made } of textures) made.dispose();
      probe.remove();
    },
  };
}

export type Paint = ReturnType<typeof makePaint>;
export { SIDE as MARK_SIZE };
