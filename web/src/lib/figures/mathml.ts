/** A part of a formula, with nothing in it that could do any harm. */
export interface Piece {
  tag: string;
  attributes: [name: string, value: string][];
  classes: string[];
  style: [name: string, value: string][];
  children: (Piece | string)[];
}

/** What the converter builds. Only what is read here matters. */
interface Raw {
  type?: string;
  text?: string;
  attributes?: Record<string, unknown>;
  classes?: string[];
  style?: Record<string, unknown>;
  children?: Raw[];
}

const words = (text: string) => new Set(text.split(/\s+/));
const TAGS = words(`math mrow mi mo mn ms mtext mspace mfrac msqrt mroot mstyle mpadded mphantom menclose msub msup msubsup
  munder mover munderover mmultiscripts mprescripts none mtable mtr mtd span`);
const ATTRIBUTES = words(`width height depth voffset lspace rspace stretchy symmetric fence separator form largeop movablelimits
  minsize maxsize accent accentunder scriptlevel displaystyle mathvariant mathcolor mathbackground mathsize linethickness
  linebreak notation rowspacing columnalign display`);
const STYLES = words(`border border-top border-right border-bottom border-left padding padding-top padding-right padding-bottom
  padding-left margin-left color font-weight text-align width height math-depth display justify-content white-space
  position right bottom left`);
const CLASS = /^((tml|chr|wbk|ff)-[\w-]+|menclose|phasor-(bottom|angle)|longdiv-(top|arc)|circle-pad|textcircle|actuarial|upstrike|downstrike|sout|mathcal|mathscr)$/;
/** No brackets, so no address, no variable and no function. */
const VALUE = /^[\w#.%+\s-]*$/;

const hyphenated = (name: string) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);

const allowed = (values: [string, unknown][], names: Set<string>) =>
  values
    .map(([name, value]): [string, string] => [name, String(value).trim()])
    .filter(([name, value]) => names.has(name) && VALUE.test(value));

const declarations = (text: unknown) =>
  String(text ?? '')
    .split(';')
    .map((part): [string, string] => [part.split(':')[0]!.trim(), part.slice(part.indexOf(':') + 1)]);

/**
 * Copies only what is known to be needed. The text of a formula comes from a
 * repository, which may be anybody's, so nothing else gets into the page:
 * no address, no name that this interface uses, no style that could fetch.
 */
export function clean(raw: Raw): (Piece | string)[] {
  if (typeof raw.text === 'string') return [raw.text];
  const children = (raw.children ?? []).flatMap(clean);
  // A loose group. Its parts stand for themselves.
  if (raw.type === undefined && !raw.attributes) return children;
  const tag = raw.type ?? 'span';
  // A bar is drawn in black, whatever the ground is.
  const bar = tag === 'mspace' && raw.attributes?.mathbackground === 'black';
  const attributes: Record<string, unknown> = { ...raw.attributes, ...(bar && { mathbackground: 'currentcolor' }) };
  const style = [
    ...Object.entries(raw.style ?? {}).map(([name, value]): [string, unknown] => [hyphenated(name), value]),
    ...declarations(attributes.style),
  ];
  return [
    {
      tag: TAGS.has(tag) ? tag : 'mrow',
      attributes: allowed(Object.entries(attributes), ATTRIBUTES),
      classes: (raw.classes ?? []).flatMap((name) => String(name).split(/\s+/)).filter((name) => CLASS.test(name)),
      style: allowed(style, STYLES),
      children,
    },
  ];
}

/** The rules of the page forbid styles in text, but not those set here one by one. */
export function build(piece: Piece | string): Node {
  if (typeof piece === 'string') return document.createTextNode(piece);
  const element =
    piece.tag === 'span'
      ? document.createElement('span')
      : (document.createElementNS('http://www.w3.org/1998/Math/MathML', piece.tag) as MathMLElement);
  for (const [name, value] of piece.attributes) element.setAttribute(name, value);
  if (piece.classes.length) element.setAttribute('class', piece.classes.join(' '));
  for (const [name, value] of piece.style) element.style.setProperty(name, value);
  element.append(...piece.children.map(build));
  return element;
}
