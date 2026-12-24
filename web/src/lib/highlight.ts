import { all, createLowlight } from 'lowlight';

const lowlight = createLowlight(all);

/** Files whose whole name tells what is in them. */
const NAMES: Record<string, string> = {
  dockerfile: 'dockerfile',
  containerfile: 'dockerfile',
  makefile: 'makefile',
  gnumakefile: 'makefile',
  justfile: 'makefile',
  'cmakelists.txt': 'cmake',
  jenkinsfile: 'groovy',
  gemfile: 'ruby',
  rakefile: 'ruby',
  '.bashrc': 'bash',
  '.zshrc': 'bash',
  '.profile': 'bash',
  '.gitconfig': 'ini',
  '.editorconfig': 'ini',
  '.npmrc': 'ini',
  'cargo.lock': 'ini',
  'poetry.lock': 'ini',
  'go.mod': 'go',
};

/** Endings that are not a name of their language. */
const MORE: Record<string, string> = {
  h: 'c',
  hh: 'cpp',
  hpp: 'cpp',
  cc: 'cpp',
  m: 'objectivec',
  mjs: 'javascript',
  cjs: 'javascript',
  mts: 'typescript',
  cts: 'typescript',
  pyi: 'python',
  mdx: 'markdown',
  vue: 'xml',
  svelte: 'xml',
  svg: 'xml',
  plist: 'xml',
  xaml: 'xml',
  csproj: 'xml',
  props: 'xml',
  targets: 'xml',
  resx: 'xml',
  zsh: 'bash',
  jsonc: 'json',
  webmanifest: 'json',
  env: 'properties',
  conf: 'ini',
  service: 'ini',
  desktop: 'ini',
};

/** By the name of a file, or by the word at the beginning of a block of code. */
export function languageOf(path: string): string | null {
  const name = path.split('/').at(-1)!.toLowerCase();
  if (NAMES[name]) return NAMES[name];
  if (name.startsWith('.env')) return 'properties';
  const ending = name.split('.').at(-1)!;
  const language = MORE[ending] ?? ending;
  return lowlight.registered(language) ? language : null;
}

const COMMANDS =
  'apt|apt-get|brew|cargo|cd|chmod|claude|cmake|cp|curl|docker|dotnet|echo|export|flutter|gh|git|go|kubectl|ls|make|mkdir|mv|node|npm|npx|pip|pnpm|python3?|rm|rsync|scp|ssh|sudo|systemctl|tar|uv|wget|yarn';

/**
 * What gives a language away, clearest first. The guesses of the library are
 * wrong for short pieces: it takes Python for CSS and Rust for C#.
 */
const SIGNS: [string, RegExp][] = [
  ['diff', /^(diff --git |@@ .* @@|--- \S+\n\+\+\+ )/m],
  ['bash', /^#!.*\b(ba|z)?sh\b/],
  ['python', /^#!.*\bpython/],
  ['xml', /^\s*<(\?xml|!doctype|[a-z][\w-]*[\s>/])[\s\S]*(<\/|\/>)/i],
  ['php', /<\?php/],
  ['cpp', /^#include\s*[<"]/m],
  ['rust', /\bfn \w+\s*[(<]|\blet mut \w|\b(println|vec|format)!|^\s*(pub )?(impl|mod|use) [\w:<]+/m],
  ['go', /^package \w+\s*$|^func (\(\w+ \*?\w+\) )?\w*\(/m],
  ['python', /^\s*(async )?(def \w+\(.*\).*|class \w+.*|for \w+.* in .*|if .*|with .*):\s*$|^from [\w.]+ import /m],
  ['csharp', /^using [\w.]+;|\bnamespace [\w.]+/m],
  ['java', /\bpublic (static |final )*(class|interface|void|enum) /],
  ['kotlin', /\bfun \w+\(|\bval \w+ = /],
  [
    'typescript',
    /\b(const|let|var) [\w{[][^=\n]*=|=> [\w({]|\bfunction\b.*\(|^(import|export) .*['"{]|^interface \w+ \{/m,
  ],
  [
    'sql',
    /^\s*(select\b[\s\S]+\bfrom|insert into|update \w+ set|delete from|create (table|index|view)|alter table)\b/i,
  ],
  ['css', /^[.#@:\w][^{}\n;]*\{\s*[\w-]+\s*:[^{}]*\}/m],
  ['ini', /^\[[\w.\- "]+\]\s*$[\s\S]*^[\w.-]+\s*=/m],
];
/** Languages that show only if every line fits. */
const WHOLE: [string, RegExp][] = [
  [
    'bash',
    new RegExp(`^(\\$ .*|#.*|((${COMMANDS})\\b|[.~]?[\\w./-]*/[\\w.-]+\\.sh\\b|\\w+=\\S* \\w).*|.*\\\\|\\s+-.*)$`),
  ],
  ['yaml', /^(\s*(- )?[\w."'/-]+:( .*)?|\s*- .*|\s*#.*|---)$/],
];

/** For code whose language nobody named. Null rather than a wrong guess. */
export function guessLanguage(text: string): string | null {
  const start = text.slice(0, 4000);
  if (/^\s*[[{]/.test(start)) {
    try {
      JSON.parse(text);
      return 'json';
    } catch {
      // Something else that begins with a bracket.
    }
  }
  const sign = SIGNS.find(([, pattern]) => pattern.test(start));
  if (sign) return sign[0];
  const lines = start.split('\n').filter((line) => line.trim());
  const whole = WHOLE.find(([, pattern]) => lines.length > 0 && lines.every((line) => pattern.test(line)));
  // A single "word: something" is a sentence as often as it is a setting.
  return whole && (whole[0] !== 'yaml' || lines.length > 2) ? whole[0] : null;
}

/** About two seconds of work. */
const MOST = 2_000_000;
/** Packed files consist of one endless line, which has to be drawn at once. */
const WIDEST = 50_000;

/** Such a text stays plain, and the interface says so. */
export const tooLong = (text: string, most = MOST) =>
  text.length > most || text.split('\n').some((line) => line.length > WIDEST);

export interface Piece {
  text: string;
  /** `keyword`, `string` and so on. Empty for plain text. */
  kind: string;
}

interface Node {
  type: string;
  value?: string;
  properties?: { className?: unknown };
  children?: Node[];
}

/** Text in pieces, never as HTML: what is in a file is not to be trusted. */
export function highlight(text: string, language: string): Piece[] {
  const pieces: Piece[] = [];
  const walk = (node: Node, kind: string) => {
    if (node.type === 'text') pieces.push({ text: node.value ?? '', kind });
    const names = node.properties?.className;
    const own = Array.isArray(names) ? String(names[0] ?? '').replace(/^hljs-/, '') : '';
    node.children?.forEach((child) => walk(child, own || kind));
  };
  walk(lowlight.highlight(language, text) as Node, '');
  return pieces;
}

/** The same line by line. What goes over several lines keeps its colour in each. */
export function highlightLines(text: string, language: string): Piece[][] {
  const lines: Piece[][] = [[]];
  for (const { text: part, kind } of highlight(text, language)) {
    part.split('\n').forEach((line, at) => {
      if (at > 0) lines.push([]);
      if (line) lines.at(-1)!.push({ text: line, kind });
    });
  }
  return lines;
}
