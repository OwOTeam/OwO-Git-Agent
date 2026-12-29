import { t } from '../texts';

export type Operation = 'merge' | 'rebase' | 'push';
type Point = [number, number];
const x = (n: number) => 55 + n * 105, MAIN = 205, SIDE = 95;

const line = ([x1, y1]: Point, [x2, y2]: Point, color: string, isDashed = false) =>
  `<path d="M${x1} ${y1}C${(x1 + x2) / 2} ${y1} ${(x1 + x2) / 2} ${y2} ${x2} ${y2}" style="stroke:var(${color})"${isDashed ? ' class="dash"' : ''}/>`;
const dot = ([cx, cy]: Point, color: string, name: string) =>
  `<circle cx="${cx}" cy="${cy}" r="13" style="stroke:var(${color})"/><text class="small" x="${cx}" y="${cy + (cy === SIDE ? -24 : 36)}">${name}</text>`;
const label = (cx: number, cy: number, name: string, color: string) =>
  `<rect x="${cx - name.length * 4.6 - 11}" y="${cy - 19}" width="${name.length * 9.2 + 22}" height="28" rx="14" style="fill:var(${color})"/><text class="on" x="${cx}" y="${cy + 1}">${name}</text>`;

/** The history of the shop: as it is, as it would become, or as it has become. */
export function graph(operation: Operation, shown: 'now' | 'after' | 'done') {
  const isAfter = shown === 'after', moved = shown !== 'now', isMerged = moved && operation === 'merge', isRebased = moved && operation === 'rebase';
  const start: Point = [x(0), MAIN], list: Point = [x(1), MAIN], cart: Point = [x(2), SIDE], free: Point = [x(3), SIDE], fix: Point = [x(2.6), MAIN];
  const next = isAfter ? '--act' : '--branch';
  let main = fix, side = free, out = line(start, list, '--strong') + line(list, fix, '--strong');
  out += `<g opacity="${isRebased ? 0.28 : 1}">${line(list, cart, '--branch')}${line(cart, free, '--branch')}${dot(cart, '--branch', t('commit.cart'))}${dot(free, '--branch', t('commit.free'))}</g>`;
  if (isMerged) { main = [x(4.6), MAIN]; out += line(fix, main, isAfter ? '--act' : '--strong', isAfter) + line(free, main, next, isAfter); }
  if (isRebased) {
    const again: Point = [x(4), SIDE]; side = [x(5.2), SIDE];
    out += line(fix, again, next, isAfter) + line(again, side, next, isAfter) + dot(again, next, `${t('commit.cart')} ′`) + dot(side, next, `${t('commit.free')} ′`);
  }
  out += dot(start, '--strong', t('commit.start')) + dot(list, '--strong', t('commit.list')) + dot(fix, '--strong', t('commit.fix'));
  if (isMerged) out += dot(main, isAfter ? '--act' : '--strong', t('commit.merge'));
  const isPushed = moved && operation === 'push', remote = isPushed ? fix : list;
  return out + label(main[0], MAIN + 74, 'main', '--label') + label(side[0], SIDE - 50, 'feature/cart', '--act') + label(remote[0], MAIN + (isPushed ? 108 : 74), 'origin/main', isPushed && isAfter ? '--act' : '--label');
}
