import type { CellState } from '@maxgraph/core';
import DOMPurify from 'dompurify';
import type { Box, Cell } from './read';
import { INK, PAPER, colour, type Style } from './styles';

export interface Place extends Box {
  outside: boolean;
}

export function placeOfLabel(state: CellState): Place {
  const style = state.style as Style;
  const offset = state.absoluteOffset;
  if (state.cell.isEdge()) return { x: offset.x, y: offset.y, width: 0, height: 0, outside: false };
  const beside = (style.labelPosition ?? 'center') !== 'center';
  const above = (style.verticalLabelPosition ?? 'middle') !== 'middle';
  const place = { x: state.x + offset.x, y: state.y + offset.y, width: state.width, height: state.height };
  // The title of a lane is in its head.
  if (style.shape === 'swimlane') {
    const head = Number(style.startSize ?? 40);
    if (Number(style.horizontal ?? 1)) place.height = Math.min(head, place.height);
    else place.width = Math.min(head, place.width);
  }
  return { ...place, outside: beside || above };
}

const FLEX = { left: 'flex-start', top: 'flex-start', center: 'center', middle: 'center', right: 'flex-end', bottom: 'flex-end' };

/** The label of a shape or line as a piece of the picture. */
export function labelOf(cell: Cell, state: CellState): string {
  const style = state.style as Style;
  const place = placeOfLabel(state);
  const html = Number(cell.style.html ?? 0) === 1;
  const wraps = style.whiteSpace === 'wrap' && place.width > 0;
  const number = (name: string, preset = 0) => Number(style[name] ?? preset) || 0;
  const font = number('fontStyle');
  const align = String(style.align ?? 'center') as keyof typeof FLEX;
  const upright = String(style.verticalAlign ?? 'middle') as keyof typeof FLEX;
  const gap = number('spacing', 2);
  // Text that runs upwards gets a lying box that is turned as a whole.
  const turned = style.horizontal !== undefined && !Number(style.horizontal) && place.width > 0;
  const [width, height] = turned ? [place.height, place.width] : [place.width, place.height];
  const [x, y] = turned
    ? [place.x + place.width / 2 - width / 2, place.y + place.height / 2 - height / 2]
    : [place.x, place.y];
  const turns = [
    number('rotation') && `rotate(${number('rotation')} ${state.x + state.width / 2} ${state.y + state.height / 2})`,
    turned && `rotate(-90 ${place.x + place.width / 2} ${place.y + place.height / 2})`,
  ].filter(Boolean);
  const ground = String(style.labelBackgroundColor ?? (cell.kind === 'edge' ? PAPER : 'none'));
  const outer = css({
    display: 'flex',
    'box-sizing': 'border-box',
    width: `${Math.max(width, 1)}px`,
    height: `${Math.max(height, 1)}px`,
    padding: [number('spacingTop'), number('spacingRight'), number('spacingBottom'), number('spacingLeft')]
      .map((extra) => `${extra + (width ? gap : 0)}px`)
      .join(' '),
    'justify-content': `unsafe ${FLEX[align] ?? 'center'}`,
    'align-items': `unsafe ${FLEX[upright] ?? 'center'}`,
  });
  const inner = css({
    flex: 'none',
    'max-width': wraps ? '100%' : 'none',
    'white-space': wraps ? 'normal' : 'nowrap',
    'overflow-wrap': 'break-word',
    'text-align': align,
    color: String(style.fontColor ?? INK),
    'font-family': `${String(style.fontFamily ?? 'Helvetica')}, Arial, sans-serif`,
    'font-size': `${number('fontSize', 12)}px`,
    'font-weight': font & 1 ? 'bold' : 'normal',
    'font-style': font & 2 ? 'italic' : 'normal',
    'text-decoration': [font & 4 && 'underline', font & 8 && 'line-through'].filter(Boolean).join(' ') || 'none',
    'line-height': '1.2',
    background: ground === 'none' ? 'transparent' : colour('labelBackgroundColor', ground),
  });
  return (
    `<foreignObject x="${x}" y="${y}" width="${Math.max(width, 1)}" height="${Math.max(height, 1)}" ` +
    `style="overflow:visible"${turns.length ? ` transform="${turns.join(' ')}"` : ''}>` +
    `<div xmlns="http://www.w3.org/1999/xhtml" style="${outer}"><div style="${inner}">` +
    `${html ? cleanHtml(cell.label) : escapeXml(cell.label).replace(/\n/g, '<br/>')}</div></div></foreignObject>`
  );
}

/** Style values come from the file: they must not end the attribute. */
const css = (rules: Record<string, string>) =>
  escapeXml(
    Object.entries(rules)
      .map(([name, value]) => `${name}:${value.replace(/[;{}]/g, '')}`)
      .join(';'),
  );

/** Harmless and well-formed: a picture has to be valid XML. */
function cleanHtml(html: string): string {
  const part = DOMPurify.sanitize(html.replace(/\sstyle=/gi, ' data-style='), { RETURN_DOM_FRAGMENT: true, FORBID_TAGS: ['style', 'form', 'input', 'button'] });
  return part ? [...part.childNodes].map((node) => new XMLSerializer().serializeToString(node)).join('') : '';
}

export const escapeXml = (text: string) =>
  text.replace(/[&<>"]/g, (letter) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[letter]!);
