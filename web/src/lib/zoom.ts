/** Where a picture lies in the window: how large it is drawn, and its upper left corner. */
export interface View {
  /** 1 shows every point of the picture as one point of the window. */
  scale: number;
  x: number;
  y: number;
}

export interface Size {
  width: number;
  height: number;
}

export interface Point {
  x: number;
  y: number;
}

/** The part of the window that no buttons cover. */
export interface Area extends Size, Point {}

/** Small pictures can grow until they fill the area, however small they are. */
const MOST = 8;

const filling = (picture: Size, area: Area) => Math.min(area.width / picture.width, area.height / picture.height);

/** Photos are never enlarged by themselves, because that only blurs them. A drawing stays sharp. */
export const fitScale = (picture: Size, area: Area, drawing = false) =>
  Math.max(drawing ? filling(picture, area) : Math.min(1, filling(picture, area)), 0.001);

export const middle = (area: Area): Point => ({ x: area.x + area.width / 2, y: area.y + area.height / 2 });

/** The whole picture, in the middle. */
export const fitted = (picture: Size, area: Area, drawing = false): View =>
  settled({ scale: fitScale(picture, area, drawing), x: 0, y: 0 }, picture, area);

/** What is smaller than the area stays in its middle, and what is larger never leaves a gap. */
export function settled({ scale, x, y }: View, picture: Size, area: Area): View {
  const place = (at: number, length: number, start: number, room: number) =>
    length <= room ? start + (room - length) / 2 : Math.min(start, Math.max(start + room - length, at));
  return {
    scale,
    x: place(x, picture.width * scale, area.x, area.width),
    y: place(y, picture.height * scale, area.y, area.height),
  };
}

/** Changes the size so that the place under `at` stays where it is. */
export function zoomed(view: View, factor: number, at: Point, picture: Size, area: Area): View {
  const least = Math.min(1, filling(picture, area));
  const most = Math.max(MOST, filling(picture, area));
  const scale = Math.min(most, Math.max(least, view.scale * factor));
  const change = scale / view.scale;
  return settled(
    { scale, x: at.x - (at.x - view.x) * change, y: at.y - (at.y - view.y) * change },
    picture,
    area,
  );
}

/** Two fingers: what lay under them stays under them. */
export function pinched(view: View, before: [Point, Point], after: [Point, Point], picture: Size, area: Area): View {
  const between = ([a, b]: [Point, Point]) => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
  const apart = ([a, b]: [Point, Point]) => Math.max(1, Math.hypot(a.x - b.x, a.y - b.y));
  const [from, to] = [between(before), between(after)];
  const larger = zoomed(view, apart(after) / apart(before), from, picture, area);
  return settled({ ...larger, x: larger.x + to.x - from.x, y: larger.y + to.y - from.y }, picture, area);
}
