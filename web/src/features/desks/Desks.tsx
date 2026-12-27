import { Armchair } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import type { Desk } from '../../api/desks';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { isGoingOn } from '../../lib/desks';
import { isBrief } from '../../lib/seats';
import type { BoardState } from '../../logic/board';
import { useDesks } from '../../logic/desks';
import { useDeskView } from '../../logic/deskView';
import { useDeskWords } from '../../logic/deskWords';
import { useKit } from '../../parts/kit';
import { part } from '../../parts/part';
import { ProjectFollow } from '../follow/ProjectFollow';
import { ProjectHold } from '../holding/ProjectHold';
import { Paces } from '../paces/Paces';
import { DeskBox } from './DeskBox';
import { DeskCard } from './DeskCard';
import { DeskViews } from './DeskViews';
import { Line } from './Line';
import { MoreDesks } from './MoreDesks';
import { Needs } from './Needs';
import { TimeBox } from './TimeBox';
import type { TimeDesk } from './Times';
import { Waiting } from './Waiting';
import { Wires } from './Wires';
import './desks.css';

/** The solid view brings a library for drawing along, so it is only loaded when it is shown. */
const Solid = part(
  () => import('./solid/Solid'),
  ({ onGiveUp }, error) => <Waiting onMissing={error && (() => onGiveUp('missing'))} />,
);

/** Below this, there is one column. It is the width of the page and not of the window. */
const NARROW = 640;

/** The colour of a place, so that it stays the same for as long as somebody sits there. */
const tintOf = (place: number) => `var(--p-seat-${place + 1})`;
const LEAD = 'var(--p-ink)';

/** Everybody who works in the project now or did today, as if they sat in one room. */
export default function Desks({ project, state: board }: { project: Project; state: BoardState }) {
  const { t } = useI18n();
  const { Card, Empty, Loading, Problem, Views, names } = useKit();
  const { read } = board.sources;
  const state = useDesks(project, read, board.parts.requested);
  const { found, view, lead, leads, seats, others, at, opened, open } = state;
  const words = useDeskWords(view?.desks ?? []);
  const page = useRef<HTMLDivElement>(null);
  const views = useRef<HTMLDivElement>(null);
  const shown = useDeskView(page);
  const [isNarrow, setNarrow] = useState(false);
  useLayoutEffect(() => {
    const element = page.current!;
    const look = () => setNarrow(element.clientWidth < NARROW);
    look();
    const watch = new ResizeObserver(look);
    watch.observe(element);
    return () => watch.disconnect();
  }, []);

  const isUnder = (desk: Desk): boolean => {
    for (let chief = state.find(desk.chief), steps = 0; chief && steps < seats.length + others.length; chief = state.find(chief.chief), steps++) {
      if (chief.id === lead?.id) return true;
    }
    return false;
  };
  const placed: TimeDesk[] = seats.map((desk, place) => ({ desk, tint: tintOf(place), isTeam: isUnder(desk) }));
  // One below the other, the line of the team would run through whoever is alone. They come last there.
  const members = isNarrow ? [...placed.filter(({ isTeam }) => isTeam), ...placed.filter(({ isTeam }) => !isTeam)] : placed;
  const rows: TimeDesk[] = [...(lead ? [{ desk: lead, tint: LEAD, isTeam: false }] : []), ...members];
  const box = ({ desk, tint, isTeam }: TimeDesk) => {
    const look = state.look(desk);
    return (
      <DeskBox
        key={desk.id}
        desk={desk}
        look={look}
        words={words}
        name={words.name(desk)}
        nick={words.nick(desk)}
        doing={words.now(look.spell, at)}
        sender={desk.chief && desk.chief !== lead?.id ? words.nameOf(desk.chief) : ''}
        age={view?.followed && state.replay.at === null && isGoingOn(look.state) ? t(desk.live ? 'desks.live' : 'desks.late') : ''}
        tint={tint}
        isLead={desk === lead}
        isAlone={desk !== lead && !isTeam}
        isOpen={opened?.id === desk.id}
        onOpen={open}
      />
    );
  };
  const switches = view && (
    <>
      {read.length > 0 && <ProjectFollow project={project} isFollowed={view.followed} onDone={found.reload} />}
      <ProjectHold project={project} />
    </>
  );
  return (
    <div className="desks" ref={page} data-moving={state.replay.at === null || state.replay.isPlaying || undefined}>
      <div className="desks__head">
        {rows.length > 0 && <p className={names.muted}>{t('desks.text')}</p>}
        {rows.length > 0 && <DeskViews ref={views} state={shown} />}
        {leads.length > 1 && shown.view === 'flat' && (
          <div className="desks__team">
            {/* It is the name of the group, too, and need not be read out twice. */}
            <span aria-hidden="true">{t('desks.team')}</span>
            <Views label={t('desks.team')} value={lead!.id} options={leads.map((desk) => ({ id: desk.id, label: words.name(desk) }))} onChange={state.choose} />
          </div>
        )}
      </div>
      <Paces />
      {/* Also above old desks: they say what goes on now, and that is not known then. */}
      {found.error && <Problem error={found.error} onRetry={found.reload} />}
      {!found.error && !view && <Loading />}
      {view && rows.length === 0 && (
        <div className="desks__start">
          <Empty icon={Armchair} title={t(read.length ? 'desks.none' : 'desks.unread')}>
            <p>{t(read.length ? 'desks.none_text' : 'desks.unread_text')}</p>
          </Empty>
          <Card>{switches}</Card>
        </div>
      )}
      {rows.length > 0 && <div className="desks__switches">{switches}</div>}
      {(rows.length > 0 || state.reading) && <Needs state={state} words={words} />}
      {rows.length > 0 && shown.view === 'solid' && <Solid state={state} words={words} isMoving={shown.isMoving} onGiveUp={shown.giveUp} onFocusLost={() => views.current?.focus()} />}
      {rows.length > 0 && shown.view === 'flat' && (
        <>
          <div className="desks__floor" data-brief={isBrief(rows.length) || undefined}>
            {rows.map(box)}
            {lead && (
              <Wires
                lead={lead.id}
                team={rows.filter(({ isTeam }) => isTeam).map(({ desk }) => desk.id)}
                events={state.events}
                arrivals={state.arrivals}
                replay={state.replay.at === null ? null : { at, pace: state.replay.pace }}
              />
            )}
          </div>
          <MoreDesks desks={others} state={state} words={words} />
          <Line desks={rows.map(({ desk }) => desk)} state={state} words={words} />
          <TimeBox rows={rows} state={state} words={words} isNarrow={isNarrow} />
        </>
      )}
      {opened && shown.view === 'flat' && <DeskCard desk={opened} state={state} words={words} tint={rows.find(({ desk }) => desk.id === opened.id)?.tint ?? LEAD} isNarrow={isNarrow} />}
    </div>
  );
}
