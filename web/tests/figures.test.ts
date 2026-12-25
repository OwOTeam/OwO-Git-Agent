import { composite, contrastRatio, parseColor } from '@mermaid-js/core/theme';
import { describe, expect, it, vi } from 'vitest';
import { mix, themeFor, toHex, type Look } from '../src/lib/figures/colours';
import { drawDiagram, type Sketch } from '../src/lib/figures/diagram';
import { drawer } from '../src/lib/figures/drawer';
import type { Flaw } from '../src/lib/figures/flaw';
import { readFormula, type Formula } from '../src/lib/figures/formula';
import { clean, type Piece } from '../src/lib/figures/mathml';
import { turns } from '../src/lib/figures/turns';

const every = (piece: Piece | string): Piece[] => (typeof piece === 'string' ? [] : [piece, ...piece.children.flatMap(every)]);
const wordsOf = (piece: Piece | string): string => (typeof piece === 'string' ? piece : piece.children.map(wordsOf).join(''));
const read = (text: string, alone = false) => readFormula({ text, alone });
const pieceOf = (text: string, alone = false) => (read(text, alone) as Formula).piece;

describe('formulas', () => {
  it('become elements for mathematics', () => {
    const piece = pieceOf('\\frac{a}{b}', true);
    expect(piece.tag).toBe('math');
    expect(every(piece).map(({ tag }) => tag)).toContain('mfrac');
    expect(wordsOf(piece)).toBe('ab');
    // An element of the page in between would end the formula there.
    expect(every(pieceOf('x^2 + \\sqrt{y} = \\sum_i i')).map(({ tag }) => tag)).not.toContain('span');
  });

  it('keep the colours and lines they need', () => {
    const styles = every(pieceOf('\\color{red} x \\begin{array}{l|r} a & b \\end{array}')).flatMap(({ style }) => style);
    expect(styles).toContainEqual(['color', '#ff0000']);
    expect(styles.map(([name]) => name)).toContain('border-right');
  });

  it('draw bars in the colour of the text', () => {
    expect(every(pieceOf('\\rule{1em}{2pt}')).flatMap(({ attributes }) => attributes)).toContainEqual(['mathbackground', 'currentcolor']);
  });

  it('say where the mistake is', () => {
    expect(read('a + \\unknown{x}')).toEqual({ reason: 'wrong', near: '\\unknown' });
    expect(read('\\frac{a')).toEqual({ reason: 'unfinished' });
  });

  it('do not run for ever', () => {
    expect(read('\\def\\a{\\a\\a}\\a')).toEqual({ reason: 'large' });
    expect(read('{'.repeat(20_000) + '}'.repeat(20_000))).toEqual({ reason: 'large' });
  });

  it('are not larger than the page can bear', () => {
    // Short to write, and half a minute of standstill to show.
    expect(read(`\\def\\a{${'x+'.repeat(200)}}${'\\a'.repeat(500)}`)).toEqual({ reason: 'large' });
    // Few elements, but every box measures the ones in it again.
    expect(read(`${'\\fbox{$'.repeat(200)}x${'$}'.repeat(200)}`)).toEqual({ reason: 'large' });
    // What people write stays far below.
    const row = Array.from({ length: 12 }, (_, at) => `a_{${at}}`).join(' & ');
    expect(read(`\\begin{pmatrix}${Array(12).fill(row).join('\\\\')}\\end{pmatrix}`, true)).toHaveProperty('piece');
    expect(read(`${'1+\\frac{1}{'.repeat(12)}x${'}'.repeat(12)}`, true)).toHaveProperty('piece');
    // Two seconds alone, but several times that beside other builds.
  }, 30_000);

  it('refuse links, pictures and styles of the author', () => {
    for (const text of [
      '\\href{javascript:alert(1)}{x}',
      '\\url{https://evil.example}',
      '\\includegraphics{https://evil.example/x.png}',
      '\\style{background:url(https://evil.example)}{x}',
      '\\class{toast}{x}',
      '\\id{root}{x}',
      '\\data{tour=x}{x}',
      '\\color{url(https://evil.example)} x',
    ]) {
      expect(read(text), text).toMatchObject({ reason: 'wrong' });
    }
  });

  it('keep words as words', () => {
    const words = wordsOf(pieceOf('\\text{<img src=x onerror=alert(1)>}'));
    expect(words.replaceAll('\u00a0', ' ')).toBe('<img src=x onerror=alert(1)>');
    expect(every(pieceOf('x \\label{root}', true)).flatMap(({ attributes }) => attributes.map(([name]) => name))).not.toContain('id');
  });

  it('let nothing through that is not known', () => {
    const [piece] = clean({
      type: 'script',
      attributes: { href: 'javascript:alert(1)', onclick: 'alert(1)', id: 'root', width: 'url(https://evil.example)', height: '2em', style: 'font-weight:bold; background: url(//evil.example)' },
      classes: ['toast', 'tml-left window'],
      style: { backgroundImage: 'url(https://evil.example)', borderTop: '1px solid', color: 'var(--ink)' },
      children: [{ text: 'alert(1)' }],
    });
    expect(piece).toEqual({
      tag: 'mrow',
      attributes: [['height', '2em']],
      classes: ['tml-left'],
      style: [['border-top', '1px solid'], ['font-weight', 'bold']],
      children: ['alert(1)'],
    });
  });
});

const look: Look = {
  ink: '#1d1d1f', muted: '#5a5a60', control: '#86868b', ground: '#ffffff', accent: '#0a5bd0', danger: '#a3203f',
  lanes: ['#5f6b80', '#4f83d1', '#a9743a', '#3f8d73', '#a0668f', '#7a78b8'], font: 'sans-serif',
};
const draw = (text: string) => drawDiagram({ text, look });

describe('diagrams', () => {
  it('are drawn without a page, with a size and in the colours of the interface', async () => {
    const { svg, width, height, words } = (await draw('flowchart LR\n A[Start] --> B[Tom & Ann]')) as Sketch;
    expect(svg).toMatch(new RegExp(`^<svg[^>]* width="${width}" height="${height}"`));
    expect(svg).toContain(look.accent);
    expect(svg).not.toContain('var(--');
    expect(words).toBe('Start, Tom & Ann');
  });

  it('say where the mistake is', async () => {
    expect(await draw('flowchart LR\n  A --> B\n  B -- [x')).toEqual({ reason: 'wrong', line: 3, near: '-- [x' });
    expect(await draw('hello world')).toEqual({ reason: 'kind' });
  });

  it('cannot switch anything off', async () => {
    const { svg } = (await draw(
      `%%{init: {"securityLevel":"loose","htmlLabels":true,"theme":"forest","themeCSS":"* { background: url(https://evil.example/a.png) }",
        "themeVariables":{"mainBkg":"#123456"},"fontFamily":"x; } @import url(https://evil.example/x.css); a {","maxTextSize":999999999}}%%
      flowchart LR
      A["<img src=https://evil.example/a.png>"] --> B["<script>alert(1)</script>"]
      click A href "javascript:alert(1)"
      click B call alert(1)`,
    )) as Sketch;
    expect(svg).not.toMatch(/<script|<style|<foreignObject|javascript:|\son\w+=|@import|<img/i);
    expect(svg).not.toContain('#123456');
    expect(svg).toContain(look.accent);
  });

  it('have an end', async () => {
    const many = (count: number, line: (at: number) => string) => Array.from({ length: count }, (_, at) => line(at)).join('\n');
    expect(await draw(`flowchart TD\n${many(9_000, (at) => `n${at} --> n${at + 1}`)}`)).toEqual({ reason: 'large' });
    expect(await draw(`flowchart TD\n${many(300, (at) => `subgraph s${at}`)}\na-->b\n${many(300, () => 'end')}`)).toEqual({ reason: 'large' });
  });

  it('keep words readable on the areas of a sequence', async () => {
    const text = `sequenceDiagram
      box rgb(200,240,255) Team
      participant A
      end
      box Navy Others
      participant B
      end
      rect rgb(191, 223, 255)
      A->>B: Hello
      rect rgba(255, 255, 0, .6)
      B->>A: Hi
      end
      end
      rect hsl(240, 60%, 20%)
      A->>B: Bye
      end`;
    for (const now of [look, { ...look, ink: '#f5f5f7', muted: '#bcbfc9', ground: '#2f323b' }]) {
      const { svg } = (await drawDiagram({ text, look: now })) as Sketch;
      const [ink, muted, ground] = [now.ink, now.muted, now.ground].map((colour) => parseColor(colour)!);
      const areas = [...svg.matchAll(/<rect class="rect"[^>]* fill="([^"]*)"/g)].map(([, fill]) => composite(parseColor(fill!)!, ground!));
      expect(areas).toHaveLength(5);
      for (const area of areas) {
        expect(contrastRatio(ink!, area)).toBeGreaterThanOrEqual(4.5);
        expect(contrastRatio(muted!, area)).toBeGreaterThanOrEqual(3);
      }
    }
    // What can be read anyway stays as it was written.
    expect(((await draw(text)) as Sketch).svg).toContain('fill="rgb(191, 223, 255)"');
  });

  it('say how small their letters are', async () => {
    expect(await draw('flowchart LR\n A --> B')).toMatchObject({ letters: 14 });
    expect(await draw('gantt\n dateFormat YYYY-MM-DD\n section One\n Done :a1, 2026-01-01, 5d')).toMatchObject({ letters: 10 });
  });

  it('read and mix colours', () => {
    expect(toHex('rgb(18, 52, 86)')).toBe('#123456');
    expect(toHex('color(srgb 1 0.5 0 / 0.5)')).toBe('#ff8000');
    expect(mix('#000000', '#ffffff', 0.5)).toBe('#808080');
    expect(themeFor(look).darkMode).toBe(false);
    expect(themeFor({ ...look, ground: '#2f323b' }).darkMode).toBe(true);
  });
});

describe('drawing in the background', () => {
  class Fake extends EventTarget {
    static all: Fake[] = [];
    jobs: string[] = [];
    stopped = false;
    constructor() {
      super();
      Fake.all.push(this);
    }
    postMessage = (job: string) => void this.jobs.push(job);
    terminate = () => void (this.stopped = true);
    say = (data: unknown) => this.dispatchEvent(Object.assign(new Event('message'), { data }));
  }
  const setUp = () => {
    vi.useFakeTimers();
    Fake.all = [];
    const dropped: string[] = [];
    const made = drawer<string, { text: string }, { text: string }>({
      start: () => new Fake() as unknown as Worker,
      limit: 1_000,
      make: (answer) => answer,
      most: 2,
      drop: ({ text }) => dropped.push(text),
    });
    return { ...made, dropped, never: new AbortController().signal };
  };

  it('does one thing after the other and keeps the results', async () => {
    const { draw, known, never, dropped } = setUp();
    const results = ['a', 'b', 'c'].map((job) => draw(job, never));
    const [worker] = Fake.all;
    expect(worker!.jobs).toEqual([]);
    worker!.say('ready');
    expect(worker!.jobs).toEqual(['a']);
    for (const text of ['A', 'B', 'C']) worker!.say({ text });
    expect(await Promise.all(results)).toEqual([{ text: 'A' }, { text: 'B' }, { text: 'C' }]);
    expect([known('a'), known('b'), known('c')]).toEqual([undefined, { text: 'B' }, { text: 'C' }]);
    expect(dropped).toEqual(['A']);
  });

  it('shows the same thing as often as somebody wants', async () => {
    const { draw, never } = setUp();
    const results = Array.from({ length: 20_000 }, () => draw('a', never));
    Fake.all[0]!.say('ready');
    Fake.all[0]!.say({ text: 'A' });
    expect(new Set(await Promise.all(results))).toEqual(new Set([{ text: 'A' }]));
    expect(Fake.all[0]!.jobs).toEqual(['a']);
  });

  it('stops what never ends, and goes on with the next', async () => {
    const { draw, known, never } = setUp();
    const [endless, next] = [draw('endless', never), draw('next', never)];
    Fake.all[0]!.say('ready');
    vi.advanceTimersByTime(1_001);
    expect(await endless).toEqual({ reason: 'slow' } satisfies Flaw);
    expect(Fake.all[0]!.stopped).toBe(true);
    Fake.all[1]!.say('ready');
    Fake.all[1]!.say({ text: 'fine' });
    expect(await next).toEqual({ text: 'fine' });
    // It is not tried again by itself.
    expect(known('endless')).toEqual({ reason: 'slow' });
  });

  it('tries again if it did not load, and says so in the end', async () => {
    const { draw, known, never } = setUp();
    const result = draw('a', never);
    for (let time = 0; time < 4; time++) {
      Fake.all.at(-1)!.dispatchEvent(new Event('error'));
      vi.advanceTimersByTime(2_000);
    }
    expect(await result).toEqual({ reason: 'missing' });
    expect(Fake.all).toHaveLength(4);
    expect(known('a')).toBeUndefined();
  });

  it('forgets what nobody waits for any more', () => {
    const { draw, never } = setUp();
    const gone = new AbortController();
    void draw('a', never);
    void draw('b', gone.signal);
    gone.abort();
    Fake.all[0]!.say('ready');
    Fake.all[0]!.say({ text: 'A' });
    expect(Fake.all[0]!.jobs).toEqual(['a']);
  });
});

describe('work for the window itself', () => {
  it('is spread over several pictures of the page', () => {
    const frames: (() => void)[] = [];
    vi.useFakeTimers();
    vi.stubGlobal('requestAnimationFrame', (run: () => void) => frames.push(run));
    const next = () => {
      frames.splice(0).forEach((run) => run());
      vi.runAllTimers();
    };
    const inTurns = turns(100);
    const { signal } = new AbortController();
    const gone = new AbortController();
    const done: string[] = [];
    // What is small is there at once.
    inTurns(60, signal, () => done.push('a'));
    inTurns(60, signal, () => done.push('b'));
    inTurns(60, signal, () => done.push('c'));
    inTurns(5_000, gone.signal, () => done.push('gone'));
    inTurns(60, signal, () => done.push('d'));
    inTurns(5_000, signal, () => done.push('large'));
    inTurns(1, signal, () => done.push('last'));
    expect(done).toEqual(['a', 'b']);
    gone.abort();
    next();
    expect(done).toEqual(['a', 'b', 'c', 'd']);
    next();
    next();
    expect(done).toEqual(['a', 'b', 'c', 'd', 'large', 'last']);
    next();
    expect(frames).toEqual([]);
    inTurns(1, signal, () => done.push('at once'));
    expect(done.at(-1)).toBe('at once');
    vi.unstubAllGlobals();
  });
});
