import mermaid, { MermaidError } from 'mermaid';
import { themeFor, type Look } from './colours';
import { excerpt, type Flaw } from './flaw';

export interface DiagramJob {
  text: string;
  look: Look;
}

export interface Sketch {
  svg: string;
  width: number;
  height: number;
  /** What is written in it, for whoever cannot see it. */
  words: string;
}

const SIGNS: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', '#39': "'", apos: "'" };

const wordsIn = (svg: string) =>
  [...svg.matchAll(/<(title|text)\b[^>]*>([\s\S]*?)<\/\1>/g)]
    .map(([, , inside]) => inside!.replace(/<[^>]*>/g, ' ').replace(/&([\w#]+);/g, (sign, name) => SIGNS[name] ?? sign).trim())
    .filter((words, at, all) => words && all.indexOf(words) === at)
    .join(', ')
    .replace(/\s+/g, ' ')
    .slice(0, 300);

/** What a text may not decide about itself: the colours are those of the interface, in light and dark. */
const OURS = ['theme', 'themeVariables', 'look', 'darkMode', 'fontFamily', 'fontSize', 'altFontFamily', 'background'];

/**
 * Draws a diagram as a picture of its own. It needs no page for that, so it
 * can run where it disturbs nobody. The library keeps links and pictures in
 * check by itself; that nothing gets out is up to the `<img>` that shows it.
 */
export async function drawDiagram({ text, look }: DiagramJob): Promise<Sketch | Flaw> {
  try {
    const { svg, width, height } = await mermaid.render('diagram', text, {
      config: {
        theme: 'base',
        themeVariables: themeFor(look),
        fontFamily: look.font,
        journey: { actorColours: look.lanes },
        secure: OURS,
        output: { cssVariables: false },
        limits: { maxSourceLength: 50_000, maxOutputLength: 2_000_000 },
      },
    });
    // As a picture it needs a size, and the ground it was made for.
    const sized = svg.replace(/^<svg\b([^>]*?) width="100%"/, `<svg$1 width="${width}" height="${height}"`);
    const [start] = /^<svg[^>]*>/.exec(sized)!;
    const [left = 0, top = 0] = (/ viewBox="([^"]*)"/.exec(start)?.[1] ?? '').split(/[\s,]+/).map(Number);
    const ground = `<rect x="${left}" y="${top}" width="${width}" height="${height}" fill="${look.ground}"/>`;
    return { svg: start + ground + sized.slice(start.length), width, height, words: wordsIn(svg) };
  } catch (error) {
    if (!(error instanceof MermaidError)) throw error;
    if (error.code === 'LIMIT') return { reason: 'large' };
    if (error.code === 'UNSUPPORTED_DIAGRAM') return { reason: 'kind' };
    if (error.code !== 'SYNTAX' && error.code !== 'SEMANTIC') throw error;
    const { line, column = 1 } = error;
    if (!line) return { reason: 'unfinished' };
    return { reason: 'wrong', line, near: excerpt((text.split('\n')[line - 1] ?? '').slice(column - 1)) };
  }
}
