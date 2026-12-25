export interface Place {
  x: number;
  y: number;
}

const ROUNDS = 300;
/** How far apart two connected ones like to be. One is the room for a box with its margin. */
const LENGTH = 1.3;
/** Keeps those together that nothing connects. With less, five of them are already wider than a window. */
const PULL = 0.5;
/** Turning by this angle again and again never comes back to the same place. */
const TURN = Math.PI * (3 - Math.sqrt(5));

/**
 * Places boxes freely, so that connected ones are near each other. All of them
 * push each other away, and every line pulls. There is no chance in it: the
 * same conversations always give the same picture. One unit is the room that
 * one box needs, so afterwards no two of them lie on each other.
 */
export function spread(count: number, links: [number, number][]): Place[] {
  const places = Array.from({ length: count }, (_, at): Place => {
    const far = 0.8 * Math.sqrt(at);
    return { x: far * Math.cos(at * TURN), y: far * Math.sin(at * TURN) };
  });
  for (let round = 0; round < ROUNDS; round += 1) {
    const moves = places.map(({ x, y }): Place => ({ x: -x * PULL, y: -y * PULL }));
    const push = (one: number, other: number, by: (distance: number) => number) => {
      const [x, y] = [places[one]!.x - places[other]!.x, places[one]!.y - places[other]!.y];
      const distance = Math.max(Math.hypot(x, y), 0.01);
      const force = by(distance) / distance;
      moves[one]!.x += x * force;
      moves[one]!.y += y * force;
      moves[other]!.x -= x * force;
      moves[other]!.y -= y * force;
    };
    for (let one = 0; one < count; one += 1) {
      for (let other = one + 1; other < count; other += 1) push(one, other, (distance) => (LENGTH * LENGTH) / distance / 4);
    }
    for (const [one, other] of links) push(one, other, (distance) => -(distance * distance) / LENGTH / 4);
    // Smaller and smaller steps, so that it comes to rest.
    const most = 0.5 * (1 - round / ROUNDS);
    places.forEach((place, at) => {
      const move = moves[at]!;
      const far = Math.max(Math.hypot(move.x, move.y), 0.0001);
      place.x += (move.x / far) * Math.min(far, most);
      place.y += (move.y / far) * Math.min(far, most);
    });
  }
  part(places);
  const [left, top] = [Math.min(...places.map(({ x }) => x)), Math.min(...places.map(({ y }) => y))];
  return places.map(({ x, y }) => ({ x: x - left, y: y - top }));
}

/** Pushes boxes off each other, along the shorter way. */
function part(places: Place[]) {
  for (let round = 0; round < ROUNDS; round += 1) {
    let isDone = true;
    for (let one = 0; one < places.length; one += 1) {
      for (let other = one + 1; other < places.length; other += 1) {
        const [a, b] = [places[one]!, places[other]!];
        const [x, y] = [a.x - b.x, a.y - b.y];
        const [overX, overY] = [1 - Math.abs(x), 1 - Math.abs(y)];
        if (overX <= 0.001 || overY <= 0.001) continue;
        isDone = false;
        const axis = overX < overY ? 'x' : 'y';
        const by = (Math.min(overX, overY) / 2 + 0.001) * ((axis === 'x' ? x : y) < 0 ? -1 : 1);
        a[axis] += by;
        b[axis] -= by;
      }
    }
    if (isDone) return;
  }
}
