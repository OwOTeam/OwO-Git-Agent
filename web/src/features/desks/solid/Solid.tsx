import { Maximize2, Minus, Plus } from 'lucide-react';
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { Desk, DeskEvent } from '../../../api/desks';
import { useI18n } from '../../../i18n';
import { inLine } from '../../../lib/desks';
import type { GaveUp } from '../../../lib/solid';
import { AGENT_NAMES } from '../../../logic/agents';
import type { DesksState } from '../../../logic/desks';
import type { DeskWords } from '../../../logic/deskWords';
import { useCrews } from '../../../logic/crews';
import { useKit } from '../../../parts/kit';
import { DESK_ITEMS, DESKS } from '../../../parts/results';
import { useColourChange } from '../../preview/figures';
import { DeskCard } from '../DeskCard';
import { Line } from '../Line';
import { MoreDesks } from '../MoreDesks';
import { TimeBox } from '../TimeBox';
import type { TimeDesk } from '../Times';
import type { Cast, Person, Wishes } from './cast';
import { AreaSign, Plate, RoomSign } from './Plate';
import { makeStage, type Stage } from './stage';
import './solid.css';

interface Props {
  state: DesksState;
  words: DeskWords;
  isMoving: boolean;
  onGiveUp: (why: GaveUp) => void;
}

const LEAD = 'var(--p-ink)';
const NOBODY = 'var(--p-control)';
/** The colour of a place, so that it stays the same for as long as somebody sits there. */
const tintOf = (place: number) => `var(--p-seat-${place + 1})`;
/** The part of the office for those who work alone. */
const ALONE = 'open';

/** All teams in one office. What is drawn follows from the moment, and every word is part of the page. */
export default function Solid({ state, words, isMoving, onGiveUp }: Props) {
  const { t } = useI18n();
  const { IconButton, names } = useKit();
  const { view, opened, open, at, replay, range } = state;
  const office = useCrews(state);
  const { open: crews, closed, single, others, wake } = office;
  const [area, setArea] = useState<string | null>(null);

  const box = useRef<HTMLDivElement>(null);
  const layer = useRef<HTMLDivElement>(null);
  const marks = useRef<HTMLSpanElement>(null);
  const stage = useRef<Stage | null>(null);

  const tints = new Map<string, string>([...crews.flatMap(({ lead, seats }) => [[lead.id, LEAD] as const, ...seats.map(({ id }, place) => [id, tintOf(place)] as const)]), ...single.seats.map(({ id }, place) => [id, tintOf(place)] as const)]);
  const chiefs = new Map(crews.flatMap(({ lead, seats, others: rest }) => [...seats, ...rest].map(({ id }) => [id, lead.id] as const)));
  /** An event can still name the record that a conversation went on from. */
  const canonical = useMemo(() => new Map<DeskEvent, DeskEvent>(), [view]);
  const known = (event: DeskEvent) => {
    let one = canonical.get(event);
    if (!one) canonical.set(event, (one = { ...event, from: state.find(event.from)?.id ?? event.from, to: state.find(event.to)?.id ?? event.to }));
    return one;
  };
  const person = (desk: Desk): Person => ({
    ...{ id: desk.id, before: desk.before, agent: desk.agent, program: AGENT_NAMES[desk.agent], look: state.look(desk) },
    tint: tints.get(desk.id) ?? NOBODY,
    began: desk.spells[0]?.from ?? null,
  });
  const events = state.events.map(known);
  const cast: Cast = {
    areas: crews.map(({ lead, seats }) => ({
      ...{ id: lead.id, lead: person(lead), seats: seats.map(person) },
      merged: events.filter(({ kind, from }) => kind === 'merged' && chiefs.get(from) === lead.id).map(({ from }) => tints.get(from) ?? NOBODY),
    })),
    closed: closed.map(({ lead }) => lead.id),
    single: single.seats.map(person),
    line: inLine(view?.desks ?? [], state.look).map(({ desk, item, its }) => ({ key: `${desk.id} ${item.id}`, state: its, tint: tints.get(desk.id) ?? NOBODY })),
    ...{ chiefs, events, arrivals: state.arrivals.map(known) },
    replay: replay.at === null ? null : { at, from: range.from, pace: replay.pace, isPlaying: replay.isPlaying },
  };

  const openRoom = (id: string) => {
    const team = closed.find(({ lead }) => lead.id === id);
    if (team) wake(team.lead);
  };
  const latest = useRef<{ cast: Cast; wishes: Wishes }>(null!);
  latest.current = { cast, wishes: { onOpen: open, onWake: openRoom, onArea: setArea, onGiveUp } };

  useLayoutEffect(() => {
    const wishes: Wishes = {
      onOpen: (id) => latest.current.wishes.onOpen(id),
      onWake: (id) => latest.current.wishes.onWake(id),
      onArea: (id) => latest.current.wishes.onArea(id),
      onGiveUp: (why) => latest.current.wishes.onGiveUp(why),
    };
    try {
      stage.current = makeStage(box.current!, layer.current!, (name) => marks.current!.querySelector<SVGElement>(`[data-mark="${name}"] svg`), wishes);
    } catch {
      // The browser had promised graphics, but there are none after all.
      wishes.onGiveUp('graphics');
      return;
    }
    return () => {
      stage.current?.release();
      stage.current = null;
    };
  }, []);
  useLayoutEffect(() => stage.current?.show(cast));
  useColourChange(() => stage.current?.repaint());
  useEffect(() => stage.current?.repaint(), [isMoving]);

  // Asked for from elsewhere, such as from the list of what the user has to do.
  const openedId = opened?.id;
  useEffect(() => {
    if (openedId && layer.current?.querySelector(`[data-desk="${CSS.escape(openedId)}"][data-away]`)) stage.current?.goTo(null);
  }, [openedId]);

  const goTo = (id: string) => {
    if (area !== id && id !== ALONE) state.choose(id);
    stage.current?.goTo(area === id ? null : id);
  };
  // The time belongs to the team one looks at, or to the one that was chosen last.
  const shown = crews.find(({ lead }) => lead.id === (area ?? state.lead?.id)) ?? crews[0];
  const alone: TimeDesk[] = single.seats.map((desk) => ({ desk, tint: tints.get(desk.id)!, isTeam: false }));
  const rows: TimeDesk[] =
    !shown || area === ALONE
      ? alone
      : [{ desk: shown.lead, tint: LEAD, isTeam: false }, ...shown.seats.map((desk) => ({ desk, tint: tints.get(desk.id)!, isTeam: true })), ...(crews.length === 1 ? alone : [])];

  const parts = crews.length + (single.seats.length > 0 ? 1 : 0);
  const plate = (desk: Desk) => {
    const look = state.look(desk);
    return (
      <Plate
        key={desk.id}
        {...{ desk, look, words }}
        name={words.name(desk)}
        doing={words.now(look.spell, at)}
        tint={tints.get(desk.id)!}
        isOpen={opened?.id === desk.id}
        onOpen={open}
        onLost={() => stage.current?.goTo(null)}
      />
    );
  };
  return (
    <>
      <section className="solid" data-parts={Math.min(3, parts)} data-near={area !== null ? 'area' : crews.length < 2 ? 'all' : undefined}>
        <div ref={box} className="solid__view" role="application" tabIndex={0} aria-label={t('desks.office')} aria-describedby="solid-keys" />
        <div ref={layer} className="solid__names">
          {crews.map(({ lead, others: rest }) =>
            crews.length > 1 ? (
              <AreaSign key={`area ${lead.id}`} sign={`area ${lead.id}`} name={words.name(lead)} note={rest.length ? t('desks.more', { count: rest.length }) : ''} isPressed={area === lead.id} onClick={() => goTo(lead.id)} />
            ) : null,
          )}
          {crews.flatMap(({ lead, seats }) => [lead, ...seats].map(plate))}
          {crews.length > 0 && single.seats.length > 0 && (
            <AreaSign key="alone" sign={`area ${ALONE}`} name={t('desks.alone')} note={single.others.length ? t('desks.more', { count: single.others.length }) : ''} isPressed={area === ALONE} onClick={() => goTo(ALONE)} />
          )}
          {single.seats.map(plate)}
          {closed.map(({ lead, members }) => (
            <RoomSign key={`room ${lead.id}`} sign={`room ${lead.id}`} name={words.name(lead)} looks={[lead, ...members].map(state.look)} onClick={() => wake(lead)} />
          ))}
          <div className="solid__line" data-over>
            <Line desks={view?.desks ?? []} state={state} words={words} />
          </div>
          <div className="solid__zoom" data-over>
            <span className={names.muted}>{t('desks.drag')}</span>
            <IconButton icon={Plus} label={t('desks.zoom_in')} onClick={() => stage.current?.zoom(1.18)} />
            <IconButton icon={Minus} label={t('desks.zoom_out')} onClick={() => stage.current?.zoom(1 / 1.18)} />
            <IconButton icon={Maximize2} label={t('desks.show_all')} onClick={() => stage.current?.goTo(null)} />
          </div>
        </div>
        <span id="solid-keys" className="visually-hidden sr">
          {t('desks.office_keys')}
        </span>
        {/* The scene draws the same pictures as the page. */}
        <span ref={marks} hidden>
          {Object.entries({ ...DESK_ITEMS, ...DESKS }).map(([name, { icon: Icon }]) => (
            <span key={name} data-mark={name}>
              <Icon />
            </span>
          ))}
        </span>
      </section>
      <MoreDesks desks={others} state={state} words={words} />
      <TimeBox rows={rows} state={state} words={words} isNarrow={false} />
      {opened && <DeskCard desk={opened} state={state} words={words} tint={tints.get(opened.id) ?? LEAD} isNarrow={false} />}
    </>
  );
}
