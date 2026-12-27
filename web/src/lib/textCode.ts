import { tooLong } from './codeSize';
import { commandPieces, looksLikeCommand, promptLine, shellPieces } from './commandColours';
import { guessInlineLanguage, guessLanguage } from './guessLanguage';
import type { highlight, languageOf, Piece } from './highlight';

export type Syntax = { kind: 'command' | 'shell' | 'transcript' | 'language' | 'named'; name?: string };

type Highlighter = { highlight: typeof highlight; languageOf: typeof languageOf };

export const plainPiece = (text: string): Piece => ({ text, kind: '' });
export const needsHighlighter = (syntax?: Syntax) => syntax?.kind === 'language' || syntax?.kind === 'named';

/** Even inside backticks, a name or an ordinary phrase is only text. */
export function inlineSyntax(text: string): Syntax | undefined {
  if (looksLikeCommand(text) || promptLine(text)) return { kind: 'command' };
  const name = guessInlineLanguage(text);
  return name ? { kind: 'language', name } : undefined;
}

export function blockSyntax(text: string, label?: string): Syntax | undefined {
  const name = label?.toLowerCase();
  if (name) {
    if (/^(text|txt|plain|plaintext|none)$/.test(name)) return undefined;
    if (/^(bash|sh|zsh|shell)$/.test(name)) return { kind: 'shell' };
    if (/^(console|shell-session|bash-session|terminal)$/.test(name)) return { kind: 'transcript' };
    return { kind: 'named', name };
  }
  const lines = text.split('\n');
  if (lines.some(promptLine)) return { kind: 'transcript' };
  const guessed = guessLanguage(text);
  if (guessed === 'bash') return { kind: 'shell' };
  if (guessed) return { kind: 'language', name: guessed };
  if (looksLikeCommand(lines.find((line) => line.trim()) ?? '')) return { kind: 'transcript' };
  return undefined;
}

export function syntaxPieces(text: string, syntax?: Syntax, highlighter?: Highlighter): Piece[] {
  if (!syntax || tooLong(text)) return [plainPiece(text)];
  if (syntax?.kind === 'command') return commandPieces(text);
  if (syntax?.kind === 'shell' || syntax?.kind === 'transcript') return shellPieces(text, syntax.kind === 'transcript');
  if (!highlighter || !syntax?.name) return [plainPiece(text)];
  const name = syntax.kind === 'named' ? highlighter.languageOf(syntax.name) : syntax.name;
  return name ? highlighter.highlight(text, name) : [plainPiece(text)];
}

export interface CodeSpan {
  /** The source outside these offsets includes the Markdown delimiters. */
  start: number;
  end: number;
  from: number;
  to: number;
  block?: true;
  syntax?: Syntax;
}

function escaped(text: string, at: number) {
  let start = at;
  while (text[start - 1] === '\\') start--;
  return (at - start) % 2 !== 0;
}

/** Match a run of backticks to the next equally long run in the same paragraph. */
export function inlineCode(text: string, offset = 0): CodeSpan[] {
  const runs = [...text.matchAll(/\x60+|\r?\n[ \t]*\r?\n/g)];
  const closing = new Map<number, number>();
  const next = new Map<number, number>();
  for (let at = runs.length - 1; at >= 0; at--) {
    const run = runs[at]![0];
    if (!run.startsWith('\x60')) {
      next.clear();
      continue;
    }
    const closes = next.get(run.length);
    if (closes !== undefined) closing.set(at, closes);
    next.set(run.length, at);
  }

  const spans: CodeSpan[] = [];
  for (let at = 0; at < runs.length; at++) {
    const closes = closing.get(at);
    if (closes === undefined) continue;
    const open = runs[at]!;
    if (escaped(text, open.index)) continue;
    const close = runs[closes]!;
    const from = open.index + open[0].length;
    const to = close.index;
    spans.push({
      start: offset + open.index, end: offset + to + close[0].length, from: offset + from, to: offset + to,
      syntax: inlineSyntax(text.slice(from, to)),
    });
    at = closes;
  }
  return spans;
}

/** Fences may be open while somebody is typing. The source offsets keep every original character. */
export function markdownCode(text: string): CodeSpan[] {
  if (!/[\x60~]/.test(text)) return [];
  const spans: CodeSpan[] = [];
  const fences = /^ {0,3}(\x60{3,}|~{3,})([^\r\n]*)(?:\r?\n|$)/gm;
  let previous = 0;
  let open: { start: number; from: number; mark: string; label?: string } | undefined;
  const add = (to: number, end: number) => {
    if (!open) return;
    const { start, from, label } = open;
    spans.push({ start, end, from, to, block: true, syntax: blockSyntax(text.slice(from, to), label) });
    previous = end;
    open = undefined;
  };
  for (const fence of text.matchAll(fences)) {
    const [raw, mark = '', info = ''] = fence;
    const end = fence.index + raw.length;
    if (open) {
      if (mark[0] === open.mark[0] && mark.length >= open.mark.length && !info.trim()) add(fence.index, end);
      continue;
    }
    if (mark.startsWith('\x60') && info.includes('\x60')) continue;
    spans.push(...inlineCode(text.slice(previous, fence.index), previous));
    open = { start: fence.index, from: end, mark, label: info.trim().split(/\s/, 1)[0] };
  }
  if (open) add(text.length, text.length);
  else spans.push(...inlineCode(text.slice(previous), previous));
  return spans;
}

/** Painting an editor must preserve the whole source, including its Markdown and line endings. */
export function markdownPieces(text: string, spans: CodeSpan[], highlighter?: Highlighter): Piece[] {
  let from = 0;
  const pieces: Piece[] = [];
  for (const span of spans) {
    if (!span.syntax) continue;
    if (span.from > from) pieces.push(plainPiece(text.slice(from, span.from)));
    pieces.push(...syntaxPieces(text.slice(span.from, span.to), span.syntax, highlighter));
    from = span.to;
  }
  if (from < text.length) pieces.push(plainPiece(text.slice(from)));
  return pieces;
}
