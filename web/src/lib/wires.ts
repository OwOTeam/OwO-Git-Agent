import type { Box } from './routes';

/** The bends of a line. */
const BEND = 10;
/** Below the main place, all lines run along one height. */
const BUS = 14;

/** Runs from the main place through the gap in front of a desk to its side. */
export function wire(lead: Box, desk: Box, gap: number, width: number): string {
  const y = desk.y + Math.min(44, desk.height / 2);
  const top = lead.y + lead.height;
  const isStacked = desk.width > width * 0.7;
  const lane = isStacked ? lead.x + 12 : desk.x - gap / 2;
  const down = `V${y - BEND}Q${lane} ${y} ${lane + BEND} ${y}H${desk.x}`;
  if (isStacked) return `M${lane} ${top}${down}`;
  const from = lead.x + lead.width / 2;
  if (Math.abs(lane - from) < 2 * BEND) return `M${lane} ${top}${down}`;
  const bus = top + BUS;
  const turn = Math.sign(lane - from);
  return `M${from} ${top}V${bus - 6}Q${from} ${bus} ${from + 6 * turn} ${bus}H${lane - BEND * turn}Q${lane} ${bus} ${lane} ${bus + BEND}${down}`;
}
