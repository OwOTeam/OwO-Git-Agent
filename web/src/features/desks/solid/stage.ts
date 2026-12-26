import { Object3D, Scene } from 'three';
import { isMoving } from '../../../lib/appearance';
import { isGoingOn } from '../../../lib/desks';
import { SETTLE, WALK_IN, type Roads } from '../../../lib/floor/comings';
import { isUnderWay, movesAt, movesOf, walkOf, type Arrival, type Move } from '../../../lib/floor/moves';
import { officeOf, type Office } from '../../../lib/floor/office';
import { areaPlate, deskPlate, isInView, roomPlate, seenOf, targetOf, type Plate, type Seen, type Target } from '../../../lib/floor/plates';
import { wayBetween, type Curve, type Point } from '../../../lib/floor/ways';
import { eventKey } from '../../../logic/desks';
import type { Cast, Person, Wishes } from './cast';
import { makeClockwork, type Situation } from './clockwork';
import { listenTo } from './controls';
import { onlyShows, unfold } from './fold';
import { makeHall } from './hall';
import { OWL_HIGH } from './keepsake';
import { makeLens } from './lens';
import { finenessFor, makeLight, makeRenderer } from './light';
import { makeNames, type Pace } from './names';
import { makePaint, type FindMark } from './paint';
import { clock, makeRoster, type Present } from './roster';
import { makeStock } from './stock';
import { makeTraffic } from './traffic';
import type { Beat, Company } from './worker';

/** What only matters for the picture: with the same, nothing has to be drawn. */
const pictureOf = ({ areas, closed, single, line, events, replay, hasStar }: Cast) => {
  const person = ({ id, tint, agent, look: { state, need, items, spell } }: Person) => [id, tint, agent, state, need, spell?.steps, items.map(({ item, state: its }) => [item.id, its])];
  return JSON.stringify([areas.map(({ id, lead, seats, merged }) => [id, person(lead), seats.map(person), merged]), closed, single.map(person), line, replay ? [replay.at, replay.isPlaying] : events.length, hasStar]);
};

const areasOf = ({ areas, open }: Office) => [...areas, ...(open ? [open] : [])];

/** The way of everybody from the door, and to whoever leads. */
function roadsOf(office: Office): Map<string, Roads> {
  const { paths } = office;
  const roads = areasOf(office).flatMap(({ id, lead, seats }) =>
    [...(lead ? [lead] : []), ...seats].map(({ key, guest }): [string, Roads] => {
      const place = `${id}/guest ${key.slice(id.length + 1)}`;
      return [key, { way: wayBetween(paths, 'door', key), visit: guest ? wayBetween(paths, key, place) : [], host: guest && lead }];
    }),
  );
  return new Map(roads);
}

/**
 * The office with everybody in it, on a canvas of its own inside `view`. It is
 * given a cast for a moment and works out the picture, forwards and backwards
 * the same. It draws only when there is something new to see.
 */
export function makeStage(view: HTMLElement, layer: HTMLElement, findMark: FindMark, wishes: Wishes) {
  const canvas = document.createElement('canvas');
  const renderer = makeRenderer(canvas);
  view.append(canvas);
  const scene = new Scene();
  const world = new Object3D();
  scene.add(world);
  const paint = makePaint(view);
  const stock = makeStock(scene, paint, findMark);
  const light = makeLight(renderer, scene, stock);
  const hall = makeHall(stock, world);
  const traffic = makeTraffic(stock, world);
  const roster = makeRoster(stock, world);
  const lens = makeLens();

  let cast: Cast | null = null;
  let office: Office | null = null;
  let planned = '';
  /** What the names were placed for. Empty while they are on their way. */
  let placed = '';
  let roads = new Map<string, Roads>();
  let news: { event: Arrival['event']; at: number }[] = [];
  let isFirst = true;
  let now: Situation = { isBusy: false, isTurning: false, hasLoops: false };

  /** Where everything stands. It only changes with the teams and the size of the window. */
  function arrange() {
    const { clientWidth: width, clientHeight: height } = view;
    if (!cast || !width || !height) return;
    const wish = { teams: cast.areas.map(({ id, seats }) => ({ id, count: seats.length })), closed: cast.closed, alone: cast.single.length, shape: width / height };
    const plateHeight = names.highest();
    const { hasStar } = cast;
    const key = JSON.stringify([wish, width, height, plateHeight, hasStar]);
    if (key !== planned) {
      planned = key;
      office = officeOf(wish);
      roads = roadsOf(office);
      hall.arrange(office, hasStar);
      traffic.stand(office.bench);
      light.fit(office);
      renderer.setPixelRatio(finenessFor(width, height));
      renderer.setSize(width, height, false);
      lens.fit(office, { width, height }, plateHeight + 8, hasStar ? OWL_HIGH : 0);
      renderer.shadowMap.needsUpdate = true;
    }
    roster.seat(cast, office!);
  }

  /** What is on its way: from the records for the past, and from what has just come in for now. */
  function moves({ replay, events, chiefs }: Cast): Move[] {
    if (!isMoving()) return [];
    if (replay) return movesAt(events, chiefs, replay.at, replay.pace);
    news = news.filter(({ at }) => isUnderWay(clock() - at));
    return movesOf(news.map(({ event, at }) => ({ event, since: clock() - at })), chiefs);
  }

  function companyOf({ one }: Present, all: Move[], { chiefs }: Cast): Company {
    const mine = one.isLead ? all.filter(({ who }) => chiefs.get(who) === one.id) : [];
    const visitor = mine.find((move) => move.kind === 'walk' && walkOf(move.who, all).far > 0.9);
    return {
      walk: one.chair.guest ? walkOf(one.id, all) : { far: 0, isBack: false },
      guest: (visitor && roster.find(visitor.who)?.chair.guest) ?? null,
      isGiving: mine.some((move) => move.kind === 'letter' && move.since < 0.6),
    };
  }

  function draw(time: number, gap: number) {
    if (!cast || !office) return;
    const { replay } = cast;
    const rate = isFirst || !isMoving() ? 1 : 1 - Math.exp(-gap * 7);
    const isLive = replay === null || replay.isPlaying;
    const isTurning = lens.move(rate);
    const { view: from } = lens.sight;
    const beat: Beat = { isLive, time: isMoving() && isLive && !clockwork.isRested() ? time : null, rate, around: from.around, bench: office.bench };
    hall.lower(from.around);

    const { all: present, grown, hasChanged } = roster.present();
    // Whoever has just been given work comes in with it. Before, there is nobody to throw a letter to.
    const newcomers = new Set(present.filter(({ times }) => times.since < WALK_IN + SETTLE).map(({ one }) => one.id));
    const all = moves(cast).filter(({ kind, who }) => kind !== 'letter' || !newcomers.has(who));
    let hasMoved = isFirst || hasChanged || all.length > 0;
    // A moment of the past that stands still needs one picture, whatever is on its way in it.
    let isBusy = isTurning || (isLive && all.length > 0);
    for (const { id } of areasOf(office)) {
      const size = id === 'open' ? 1 : grown(id);
      hall.grow(id, size);
      if (size > 0 && size < 1) {
        hasMoved = true;
        isBusy ||= isLive;
      }
    }
    const lines = new Map<string, Curve>();
    for (const somebody of present) {
      const { one, worker, times } = somebody;
      const road = roads.get(one.chair.key) ?? { way: [one.chair, one.chair], visit: [], host: null };
      const found = worker.show(one, times, road, companyOf(somebody, all, cast), beat, time, somebody.grown);
      hasMoved ||= found.hasMoved;
      isBusy ||= found.isBusy;
      if (one.chair.line && somebody.grown === 1) lines.set(one.id, one.chair.line);
    }
    hall.connect(lines);
    if (traffic.queue(cast.line, rate, beat.time)) isBusy = hasMoved = true;
    pileUp(cast, office, all);
    fly(office, all, from.around, from.above);
    stock.fade('halo', beat.time === null ? 1 : 0.76 + 0.24 * Math.sin(beat.time * 2.1));

    if (hasMoved) renderer.shadowMap.needsUpdate = true;
    stock.gather(world);
    renderer.render(scene, lens.camera);
    if (place({ rate, canFold: true, isTurning })) isBusy = true;
    isFirst = false;
    now = { isBusy: isBusy || (replay?.isPlaying ?? false), isTurning, hasLoops: replay === null && present.some(({ one }) => isGoingOn(one.look.state)) };
  }

  /** What is still in the air is not on the pile yet. */
  function pileUp({ areas, chiefs }: Cast, { areas: places }: Office, all: Move[]) {
    traffic.dropPiles(areas.map(({ id }) => id));
    areas.forEach(({ id, merged }, at) => {
      const inAir = all.filter((move) => move.kind === 'brick' && chiefs.get(move.who) === id).length;
      traffic.pile(id, places[at]!.pile, merged.slice(0, merged.length - inAir));
    });
  }

  function fly({ areas }: Office, all: Move[], around: number, above: number) {
    traffic.fly(
      all.flatMap((move) => {
        const one = roster.find(move.who);
        const area = areas.find(({ id }) => id === one?.area);
        if (!one || !area?.lead) return [];
        const [from, to]: [Point, Point] = move.kind === 'brick' ? [one.chair, area.pile] : [area.lead, one.chair];
        return [{ move, tint: one.tint, line: one.chair.line, from, to, around, above }];
      }),
    );
  }

  /** Where the names stand. Says whether one is still on its way. */
  function place(pace: Pace): boolean {
    if (!office) return false;
    const { sight, area: only } = lens;
    // Somebody who types moves no name.
    const from = JSON.stringify([sight, only, pace.isTurning, names.measured, roster.people.map((one) => [one.id, one.look.need, roster.placeOf(one)])]);
    if (from === placed) return false;
    const plates: Plate[] = [];
    const seen: Seen[] = [];
    const { mark } = names;
    // Whoever waits for the user keeps the name first, then those who lead. The signs repeat their names.
    const label = (id: string, rank: number) => {
      const size = names.sizeOf(id);
      return size && { id, size, mark, rank };
    };
    for (const one of roster.people) {
      const at = roster.placeOf(one);
      if (!isInView(sight, at)) continue;
      seen.push(seenOf(sight, one.id, at, one.agent));
      const name = label(one.id, one.look.need !== null ? 0 : one.isLead ? 1 : 2);
      if (name) plates.push(deskPlate(sight, at, one.agent, name));
    }
    for (const area of areasOf(office)) {
      const name = label(`area ${area.id}`, 3);
      if (name && (only === null || only === area.id)) plates.push(areaPlate(sight, area, name));
    }
    for (const room of only === null ? office.rooms : []) {
      const name = label(`room ${room.id}`, 2);
      if (name) plates.push(roomPlate(sight, room, name));
    }
    const isBusy = names.place(plates, seen, sight.size, pace);
    placed = isBusy ? '' : from;
    return isBusy;
  }

  function targets(): Target[] {
    const { sight } = lens;
    const desks = roster.people.map((one) => targetOf(sight, one.id, roster.placeOf(one), one.isLead ? 1.9 : 1.5, 2.5, 0.9, 1.3));
    const walkers = roster.people.flatMap((one) => {
      const at = roster.walkerOf(one);
      return at ? [targetOf(sight, one.id, at, 0.7, 2, 0.5, 0.5)] : [];
    });
    return [...desks, ...walkers, ...(office?.rooms ?? []).map((room) => targetOf(sight, `room ${room.id}`, { ...room, turn: 0 }, 1.95, 1.75, 1.3, 1.3))];
  }

  /** A click on somebody is one on the name, also for a finger that has to see it first. */
  function onHit(id: string | null, pointer: string) {
    const plate = id === null ? null : names.elementOf(id);
    if (plate && onlyShows(plate, pointer)) return unfold(plate);
    const shown = document.activeElement;
    if (id === null && pointer === 'touch' && shown instanceof HTMLElement && layer.contains(shown)) shown.blur();
    if (id?.startsWith('room ')) wishes.onWake(id.slice(5));
    else wishes.onOpen(id);
  }

  const goTo = (id: string | null) => {
    lens.goTo(id);
    wishes.onArea(lens.area);
    clockwork.wake();
  };
  const zoom = (by: number) => {
    lens.zoom(by);
    clockwork.wake();
  };
  const refit = () => {
    arrange();
    place({ rate: 1, canFold: false, isTurning: now.isTurning });
    clockwork.wake();
  };

  const clockwork = makeClockwork(view, { now: () => now, draw, onSlow: () => wishes.onGiveUp('slow') });
  const names = makeNames(layer, () => refit());
  const letGo = listenTo(view, {
    turn: (around, above) => {
      lens.turn(around, above);
      clockwork.wake();
    },
    zoom,
    reset: () => goTo(null),
    targets,
    onHit,
  });
  const onLost = () => wishes.onGiveUp('lost');
  canvas.addEventListener('webglcontextlost', onLost);
  const sizes = new ResizeObserver(refit);
  sizes.observe(view);
  light.paint();

  return {
    show: (next: Cast) => {
      const isSame = cast !== null && pictureOf(cast) === pictureOf(next);
      const known = new Set(news.map(({ event }) => eventKey(event)));
      news = next.replay ? [] : [...news, ...next.arrivals.filter((event) => !known.has(eventKey(event))).map((event) => ({ event, at: clock() }))];
      cast = next;
      if (isSame) return;
      arrange();
      clockwork.wake();
    },
    goTo,
    zoom,
    /** The theme or the movement has changed. */
    repaint: () => {
      paint.repaint();
      light.paint();
      clockwork.wake();
    },
    release: () => {
      canvas.removeEventListener('webglcontextlost', onLost);
      clockwork.release();
      letGo();
      sizes.disconnect();
      names.release();
      hall.release();
      light.release();
      stock.release();
      paint.release();
      renderer.dispose();
      // Otherwise the browser keeps it until it cleans up, and allows only a few.
      renderer.forceContextLoss();
      canvas.remove();
    },
  };
}

export type Stage = ReturnType<typeof makeStage>;
