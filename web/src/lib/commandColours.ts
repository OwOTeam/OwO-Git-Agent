import type { Piece } from './highlight';

/** Whoever pastes a whole file into a command gets it plain. */
const MOST = 60_000;

/** The first that fits counts. Together they fit any text, so that nothing is ever left out. */
const PARTS = new RegExp(
  [
    String.raw`(?<space>(?:[ \t\r]|\\\r?\n)+)`,
    String.raw`(?<line>\n)`,
    String.raw`(?<note>(?<![^\s;&|()])#[^\n]*)`,
    String.raw`(?<text>\$?'[^']*'?|\$?"(?:[^"\\]|\\[^])*"?)`,
    String.raw`(?<here><<-?[ \t]*(?<quote>['"]?)(?<end>\w+)\k<quote>)`,
    String.raw`(?<into>(?:(?<![^\s;&|()])\d)?(?:<<<|>>|&>>?|[<>]&|[<>])(?:(?<=&)[\d-])?)`,
    String.raw`(?<then>&&|\|\||;;|\|&|[;|&])`,
    String.raw`(?<open>\$?\(|(?<![^\s;&|()]){(?=\s))`,
    String.raw`(?<close>\)|(?<![^\s;&|()])}(?=[\s;&|)]|$))`,
    String.raw`(?<known>\$(?:\w+(?::\w+)?|\{[^}\n]*\}?|[@*#?$!]))`,
    String.raw`(?<bare>(?:\\[^]|[^\s'"$;&|<>(){}\\])+|[^])`,
  ].join('|'),
  'y',
);

/** After these comes a command, as at the beginning. */
const BEFORE = new Set(['if', 'then', 'else', 'elif', 'do', 'while', 'until', '!', 'time']);
const WORDS = new Set(['for', 'case', 'select', 'function', 'fi', 'done', 'esac', 'return', 'exit', 'break', 'continue']);
/** Programs that run another one. */
const WRAPPERS = new Set(['sudo', 'env', 'nohup', 'exec', 'nice', 'ionice', 'timeout', 'xargs', 'command', 'setsid']);
/** Programs whose next word says what they do. */
const FAMILIES = new Set(
  'git gh npm pnpm yarn bun cargo rustup go docker podman kubectl systemctl pip uv apt apt-get dnf brew winget dotnet flutter owo-git-agent'.split(' '),
);

const nameOf = (word: string) => word.split(/[\\/]/).at(-1)!.replace(/\.exe$/i, '');

/** Where the reader is in a command. */
interface Place {
  /** The next word is the name of a program. */
  first: boolean;
  program: string;
  /** The next word says what the program does. */
  verb: boolean;
  /** The next word belongs to the option before it. */
  value: boolean;
  /** `for x in`, `$x = …`. */
  after: '' | 'loop' | 'variable';
}
const start = (): Place => ({ first: true, program: '', verb: false, value: false, after: '' });

/**
 * A line for a shell in pieces with colours: programs, options, texts and what joins commands. It reads bash and
 * PowerShell well enough to look at, and decides nothing. Together the pieces are always the text itself.
 */
export function commandPieces(text: string): Piece[] {
  if (text.length > MOST) return [{ text, kind: '' }];
  const pieces: Piece[] = [];
  const add = (part: string, kind: string) => {
    const last = pieces.at(-1);
    if (last?.kind === kind) last.text += part;
    else if (part) pieces.push({ text: part, kind });
  };
  let place = start();
  const outside: { place: Place; word: string | null }[] = [];
  /** The ends of the texts that begin in the next line. */
  const ends: string[] = [];
  /** The colour of the word that goes on, or null between two words. */
  let word: string | null = null;

  /** Something that is not spelled out stands for a word. */
  const stands = (after: Place['after'] = '') => {
    if (word === null && place.value) place.value = false;
    else if (word === null && place.first) place = { ...start(), first: false, after };
    word ??= '';
  };
  const option = (part: string) => {
    const [name] = part.split('=', 1) as [string];
    add(name, 'attr');
    add(part.slice(name.length), '');
    // `git -C ../shop push`, `git -c name=value push`
    if (place.verb && /^-[Cc]$/.test(part)) place.value = true;
    // `owo-git-agent queue -- npm test`
    if (part === '--' && place.program === 'owo-git-agent') place = start();
    return part === name ? 'attr' : '';
  };
  const begin = (part: string): string => {
    const plain = (kind = '') => (add(part, kind), kind);
    if (place.value) {
      place.value = false;
      return plain();
    }
    if (!place.first) {
      if (part.startsWith('-')) return option(part);
      if (place.after === 'loop' && part === 'in') return plain('keyword');
      if (place.after === 'variable' && part === '=') {
        place = start();
        return plain('operator');
      }
      if (!place.verb) return plain();
      place.verb = false;
      return plain('title');
    }
    const name = /^\w+\+?=/.exec(part)?.[0];
    if (name) {
      add(name, 'attr');
      add(part.slice(name.length), '');
      return '';
    }
    if (BEFORE.has(part)) return plain('keyword');
    if (part.startsWith('-')) return option(part);
    // `$ npm test` as in a terminal, `timeout 60 npm test`
    if (/^(\$|\d+[smhd]?)$/.test(part)) return plain();
    if (WORDS.has(part)) {
      place = { ...start(), first: false, after: /^(for|case|select)$/.test(part) ? 'loop' : '' };
      return plain('keyword');
    }
    const program = nameOf(part);
    place = { ...start(), first: WRAPPERS.has(program), program, verb: FAMILIES.has(program) };
    return plain('title');
  };

  PARTS.lastIndex = 0;
  for (let at = 0; at < text.length; at = PARTS.lastIndex) {
    PARTS.lastIndex = at;
    const found = PARTS.exec(text)!;
    const part = found[0];
    const is = found.groups!;
    if (is.bare !== undefined) {
      if (word === null) word = begin(part);
      else add(part, word);
      continue;
    }
    if (is.text !== undefined || is.known !== undefined) {
      add(part, is.text === undefined ? 'literal' : 'string');
      stands(is.known === undefined ? '' : 'variable');
      continue;
    }
    if (is.open !== undefined) {
      if (part === '$(') stands();
      outside.push({ place, word });
      // `list=(a b)` holds words, no command.
      place = { ...start(), first: part !== '(' || text[at - 1] !== '=' };
      word = null;
    } else if (is.close !== undefined) ({ place, word } = outside.pop() ?? { place: start(), word: null });
    else if (is.then !== undefined || is.line !== undefined) place = start();
    else if (is.end !== undefined) ends.push(is.end);
    if (is.close === undefined) word = null;
    add(part, is.note !== undefined ? 'comment' : is.space !== undefined || is.line !== undefined ? '' : 'operator');
    if (is.line === undefined) continue;
    for (let end = ends.shift(); end !== undefined; end = ends.shift()) {
      const from = PARTS.lastIndex;
      const stop = new RegExp(`^\\t*${end}$`, 'm').exec(text.slice(from));
      const to = stop ? from + stop.index : text.length;
      add(text.slice(from, to), 'string');
      add(stop?.[0] ?? '', 'operator');
      PARTS.lastIndex = to + (stop?.[0].length ?? 0);
    }
  }
  return pieces;
}

/** The same word by word, for places where a line only breaks between two words. */
export function commandWords(text: string): Piece[][] {
  const words: Piece[][] = [[]];
  for (const { text: part, kind } of commandPieces(text)) {
    part.split(' ').forEach((word, at) => {
      if (at > 0) words.push([]);
      if (word) words.at(-1)!.push({ text: word, kind });
    });
  }
  return words;
}
