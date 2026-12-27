import { all, createLowlight } from 'lowlight';

export { tooLong } from './codeSize';
export { guessLanguage } from './guessLanguage';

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
