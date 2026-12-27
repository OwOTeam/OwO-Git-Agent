import { describe, expect, it } from 'vitest';
import { insideOf } from '../src/lib/formulas';
import { readBlocks } from '../src/lib/markdown';

/** The formulas in a text, each with its signs. */
const found = (text: string) =>
  readBlocks(text, 'file', true).flatMap(({ html }) =>
    [...html.matchAll(/<span data-formula="(\w+)">([^<]*)<\/span>/g)].map(([, kind, raw]) => `${kind}:${raw}`),
  );

describe('what counts as a formula', () => {
  it('knows the ways GitHub writes them', () => {
    expect(found('The energy $E = mc^2$ is known.')).toEqual(['line:$E = mc^2$']);
    expect(found('Both $a$, ($b$) and $c$.')).toEqual(['line:$a$', 'line:$b$', 'line:$c$']);
    expect(found('With code signs: $`a_1 * b_1`$.')).toEqual(['line:$`a_1 * b_1`$']);
    expect(found('$$\n\\frac{a}{b}\n$$')).toEqual(['alone:$$\n\\frac{a}{b}\n$$']);
    expect(found('Text above\n$$x^2$$\ntext below')).toEqual(['alone:$$x^2$$']);
    expect(found('- one\n\n  $$\n  x\n  $$\n')).toEqual(['alone:$$\nx\n$$']);
    expect(found('其中$x$是未知数')).toEqual(['line:$x$']);
  });

  it('takes signs of Markdown inside as part of the formula', () => {
    expect(found('$a_1 + b_1$ and $x*y*z$')).toEqual(['line:$a_1 + b_1$', 'line:$x*y*z$']);
    expect(found('$\\text{for \\$5}$')).toEqual(['line:$\\text{for \\$5}$']);
  });

  it('knows formulas with brackets around them and in them', () => {
    expect(found('函数$f$(见下)')).toEqual(['line:$f$']);
    expect(found('$(a+b)^2$ and ${n \\choose k}$, $\\{x\\}${}')).toEqual([
      'line:$(a+b)^2$',
      'line:${n \\choose k}$',
      'line:$\\{x\\}$',
    ]);
    expect(found('$2\\pi$, $2π$ and $5x+3$')).toEqual(['line:$2\\pi$', 'line:$2π$', 'line:$5x+3$']);
  });

  it('leaves prices alone', () => {
    for (const text of [
      '$5 to $10',
      'from $5-$10 a month',
      '$5, $6, and $7',
      'It costs $5, or US$ 10',
      'US$5 and US$6$',
      '$20 million and more, A$ 30',
      '5$ oder 10$',
      '\\$x\\$',
      '$5或6$',
      '$5元，另加$',
      'costs $5, regex `^a$`',
    ]) {
      expect(found(text), text).toEqual([]);
      expect(readBlocks(text, 'file', true), text).toEqual(readBlocks(text));
    }
  });

  it('leaves names and commands alone', () => {
    for (const text of [
      'Set $HOME and $PATH',
      '$HOME/$USER',
      '`$a$`',
      '```sh\necho $a\n```',
      'pid $$ or $$ again',
      '$(date) or $(pwd)',
      '${HOME}/bin:${PATH}',
      '$(pwd)/$(date)',
      '${{ a }}-${{ b }}',
      '$${a}/$${b}',
      '用 $HOME 或 `$`',
      'either $`a` or `b`$',
    ]) {
      expect(found(text), text).toEqual([]);
    }
  });

  it('stays out of texts that do not want any', () => {
    expect(readBlocks('$x$')[0]!.html).toBe('<p>$x$</p>\n');
  });

  it('never makes elements out of a formula', () => {
    expect(readBlocks('$<img src=x onerror=alert(1)>$', 'file', true)[0]!.html).not.toContain('<img');
  });

  /** How many times longer it takes for four times the text. It would be sixteen times if every sign looked at all others.
   *  Counted in the time of the processor: on a busy computer, the clock also counts what others do. */
  const spent = () => {
    const { user, system } = process.cpuUsage();
    return user + system;
  };
  function growth(text: (size: number) => string, size: number) {
    const takes = (length: number) =>
      Math.min(
        ...[1, 2, 3].map(() => {
          const whole = text(length);
          const start = spent();
          readBlocks(whole, 'file', true);
          return spent() - start;
        }),
      );
    takes(size / 8);
    const short = takes(size / 4);
    return takes(size) / short;
  }

  it('takes only as much longer as a text full of signs is longer', { timeout: 60_000 }, () => {
    expect(growth((size) => `${'$a '.repeat(size)}\n\n${'$$\n\n'.repeat(size / 4)}`, 20_000)).toBeLessThan(12);
  });

  it('takes only as much longer as a text with many formulas is longer', { timeout: 60_000 }, () => {
    const text = (size: number) => 'Words and $$x$$ in the middle of them.\n\n'.repeat(size);
    expect(readBlocks(text(1_000), 'file', true)).toHaveLength(1_000);
    expect(growth(text, 10_000)).toBeLessThan(12);
  });

  it('finds what is between the signs', () => {
    expect(['$a$', '$`b`$', '$$\nc\n$$'].map(insideOf)).toEqual(['a', 'b', 'c']);
  });
});
