import { all, attribute, isOn, kid, kids } from './package';

/** How one level of a list counts. */
interface Level {
  format: string;
  /** Such as `%1.%2`. */
  pattern: string;
  start: number;
}

/** The numbers and dots of lists. The file only says how to count. */
export class Numbering {
  private readonly lists = new Map<string, Level[]>();
  private readonly counters = new Map<string, number[]>();

  constructor(root: Element | null) {
    const shapes = new Map<string, Level[]>();
    for (const shape of kids(root, 'abstractNum')) {
      const levels: Level[] = [];
      for (const level of kids(shape, 'lvl')) levels[Number(attribute(level, 'ilvl')) || 0] = readLevel(level);
      shapes.set(attribute(shape, 'abstractNumId') ?? '', levels);
    }
    for (const list of kids(root, 'num')) {
      const levels = [...(shapes.get(attribute(kid(list, 'abstractNumId'), 'val') ?? '') ?? [])];
      for (const change of kids(list, 'lvlOverride')) {
        const at = Number(attribute(change, 'ilvl')) || 0;
        const level = kid(change, 'lvl');
        const start = attribute(kid(change, 'startOverride'), 'val');
        if (level) levels[at] = readLevel(level);
        else if (start && levels[at]) levels[at] = { ...levels[at], start: Number(start) };
      }
      this.lists.set(attribute(list, 'numId') ?? '', levels);
    }
  }

  /** What stands in front of the next paragraph of a list. */
  next(list: string, at: number): string | undefined {
    const levels = this.lists.get(list);
    const level = levels?.[at];
    if (!level || level.format === 'none') return undefined;
    if (level.format === 'bullet') return '•';
    const counts = this.counters.get(list) ?? [];
    counts[at] = (counts[at] ?? level.start - 1) + 1;
    // A new item starts the levels below it again.
    counts.length = at + 1;
    this.counters.set(list, counts);
    return level.pattern.replace(/%(\d)/g, (_whole, digit: string) => {
      const index = Number(digit) - 1;
      return write(counts[index] ?? levels[index]?.start ?? 1, levels[index]?.format ?? 'decimal');
    });
  }
}

const readLevel = (level: Element): Level => ({
  format: attribute(kid(level, 'numFmt'), 'val') ?? 'decimal',
  pattern: attribute(kid(level, 'lvlText'), 'val') ?? '',
  start: Number(attribute(kid(level, 'start'), 'val') ?? 1),
});

const ROMAN: [string, number][] = [
  ['m', 1000], ['cm', 900], ['d', 500], ['cd', 400], ['c', 100], ['xc', 90],
  ['l', 50], ['xl', 40], ['x', 10], ['ix', 9], ['v', 5], ['iv', 4], ['i', 1],
];

export function write(number: number, format: string): string {
  if (format === 'lowerLetter' || format === 'upperLetter') {
    // After z comes aa, then bb.
    const letter = String.fromCharCode(97 + ((number - 1) % 26)).repeat(Math.ceil(number / 26));
    return format === 'upperLetter' ? letter.toUpperCase() : letter;
  }
  if (format === 'lowerRoman' || format === 'upperRoman') {
    let rest = number;
    const text = ROMAN.map(([sign, value]) => {
      const times = Math.floor(rest / value);
      rest -= times * value;
      return sign.repeat(times);
    }).join('');
    return format === 'upperRoman' ? text.toUpperCase() : text;
  }
  if (format === 'decimalZero') return String(number).padStart(2, '0');
  if (/chinese|japaneseCounting|ideograph|taiwanese/i.test(format)) return chinese(number);
  return String(number);
}

function chinese(number: number): string {
  if (number > 99) return String(number);
  const digits = '零一二三四五六七八九';
  const [tens, ones] = [Math.floor(number / 10), number % 10];
  return `${tens > 1 ? digits[tens] : ''}${tens ? '十' : ''}${ones || !tens ? digits[ones] : ''}`;
}

/** What the name of a style means for the text below it. */
export interface Style {
  heading?: number;
  quote?: boolean;
  list?: { id: string; level: number };
  tags: string[];
}

/** Styles build on each other, so what is missing comes from the one below. */
export function readStyles(root: Element | null): (id: string | null) => Style {
  const elements = new Map(kids(root, 'style').map((style) => [attribute(style, 'styleId') ?? '', style]));
  const known = new Map<string, Style>();
  const find = (id: string | null, depth = 0): Style => {
    const element = id ? elements.get(id) : undefined;
    if (!id || !element || depth > 20) return { tags: [] };
    const ready = known.get(id);
    if (ready) return ready;
    const below = find(attribute(kid(element, 'basedOn'), 'val'), depth + 1);
    const name = (attribute(kid(element, 'name'), 'val') ?? '').toLowerCase();
    const outline = attribute(kid(element, 'pPr', 'outlineLvl'), 'val');
    const numbered = kid(element, 'pPr', 'numPr');
    const named = name.match(/^heading (\d)$/)?.[1];
    const heading = named ? Number(named) : name === 'title' ? 1 : name === 'subtitle' ? 2 : undefined;
    // Level nine of the outline is plain text.
    const outlined = outline !== null && Number(outline) < 9 ? Number(outline) + 1 : undefined;
    const character = attribute(element, 'type') === 'character';
    const style: Style = {
      heading: heading ?? outlined ?? below.heading,
      quote: /\bquote$/.test(name) || below.quote,
      list: numbered
        ? {
            id: attribute(kid(numbered, 'numId'), 'val') ?? below.list?.id ?? '',
            level: Number(attribute(kid(numbered, 'ilvl'), 'val') ?? 0),
          }
        : below.list,
      tags: character ? tagsOf(kid(element, 'rPr'), below.tags) : [],
    };
    known.set(id, style);
    return style;
  };
  return find;
}

/** The tags for a run of letters. Always in the same order. */
export function tagsOf(look: Element | undefined, base: string[] = []): string[] {
  const has = (name: string, tag: string) => {
    const element = kid(look, name);
    return element ? isOn(element) : base.includes(tag);
  };
  const raised = attribute(kid(look, 'vertAlign'), 'val');
  return [
    has('b', 'b') && 'b',
    has('i', 'i') && 'i',
    has('u', 'u') && 'u',
    (has('strike', 's') || has('dstrike', 's')) && 's',
    raised === 'superscript' && 'sup',
    raised === 'subscript' && 'sub',
  ].filter((tag): tag is string => Boolean(tag));
}

export const hasAny = (root: Element, ...names: string[]) => names.some((name) => all(root, name).length > 0);
