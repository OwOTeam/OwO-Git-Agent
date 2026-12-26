/** The corners of a star with five points around the middle, the uppermost first. `y` goes down, as in the page. */
export function starCorners(outer: number, inner = outer * 0.52): [x: number, y: number][] {
  return Array.from({ length: 10 }, (_, at) => {
    const far = at % 2 ? inner : outer;
    const angle = (at * Math.PI) / 5;
    return [far * Math.sin(angle), -far * Math.cos(angle)];
  });
}

/** The same as a path for a drawing. */
export const starPath = (x: number, y: number, outer: number) =>
  `M${starCorners(outer)
    .map(([right, down]) => `${(x + right).toFixed(2)} ${(y + down).toFixed(2)}`)
    .join('L')}Z`;
