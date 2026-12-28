import { useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { Desk, DeskEvent, DeskPage, DesksView } from '../api/desks';
import type { Agent, Project } from '../api/types';
import { isMoving } from '../lib/appearance';
import { dayBefore, deskOf, eventsUntil, lookAt, needsAt, rangeOf } from '../lib/desks';
import { around, leadsOf, seated, teamOf } from '../lib/seats';
import { sameContent, useResource } from '../lib/useResource';
import { useAnswered, useFollowNews } from './follow';
import { useRequestsAtDesk } from './requests';
import { useFamily } from './trees';
import { useReplay } from './replay';

const FRESH = 5_000;
/** The minutes go on, also while nobody does anything. */
const TICK = 10_000;
/** Milliseconds that something new is under way. */
export const FLIGHT = 1_000;
/** What is older when it arrives was only read late. */
const NEWS = 60;

const clock = () => Math.floor(Date.now() / 1000);

function useTick() {
  const [, tick] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => document.visibilityState === 'visible' && tick((count) => count + 1), TICK);
    return () => clearInterval(timer);
  }, []);
}

/** The same act can be there twice: handed out, and its answer. */
export const eventKey = ({ kind, id, at, from }: DeskEvent) => [kind, id, at, from].join(' ');

/** What has just come in, for as long as it is shown on its way. */
function useArrivals(events: DeskEvent[] | undefined, now: number) {
  const known = useRef<Set<string> | null>(null);
  const [fresh, setFresh] = useState<DeskEvent[]>([]);
  const time = useRef(now);
  time.current = now;
  useEffect(() => {
    if (!events) return;
    const old = known.current;
    known.current = new Set(events.map(eventKey));
    const news = old ? events.filter((event) => !old.has(eventKey(event)) && event.at > time.current - NEWS) : [];
    if (news.length && isMoving()) setFresh(news);
  }, [events]);
  // On its own, so that it also ends when the next answer comes in between.
  useEffect(() => {
    if (!fresh.length) return;
    const timer = setTimeout(() => setFresh([]), FLIGHT);
    return () => clearTimeout(timer);
  }, [fresh]);
  return fresh;
}

/** Who sits where, what everybody does at the moment that is shown, and what the user has to do. */
export function useDesks(project: Project, read: Agent[], requested: { desk?: string | null }) {
  useTick();
  const now = clock();
  const since = dayBefore(now);
  const url = `/projects/${project.id}/board/desks`;
  const from = new Date(since * 1000).toISOString();
  const found = useResource(`${url} ${from} ${read.join()}`, () => api.get<DesksView>(url, { since: from }), FRESH, sameContent);
  // Before noon, the time that is read moves on with every hour. The desks stay meanwhile.
  const last = useRef<DesksView | undefined>(undefined);
  if (found.data) last.current = found.data;
  const view = found.data ?? last.current;
  const desks = view?.desks ?? [];
  useFollowNews(view?.project ?? project.id, view?.followed ?? false, found.reload);
  const family = useFamily();
  const reading = useRequestsAtDesk(view?.project ?? project.id, family.of(project).map((tree) => tree.project.id));
  const answer = useAnswered(project.id, found.reload);

  const replay = useReplay(rangeOf(desks, since, now));
  const at = replay.at ?? now;
  const waiting = view ? needsAt(view.needs, now) : [];

  const [chosen, choose] = useState<string | null>(null);
  const shown = useRef<string | null>(null);
  const leads = leadsOf(desks);
  const lead = deskOf(leads, chosen ?? shown.current) ?? leads[0] ?? null;
  shown.current = lead?.id ?? null;

  // The seats belong to the present. Looking back does not move anybody.
  const members = around(desks, lead, leads);
  const places = useRef<Record<string, string[]>>({});
  const key = lead?.id ?? '';
  // Whoever goes on in a new record keeps the seat, and so does the team.
  const known = [key, ...(lead?.before ?? [])].flatMap((id) => places.current[id] ?? []);
  const kept = [...new Set(known.map((id) => deskOf(members, id)?.id ?? id))];
  const seats = seated(kept, members, (desk) => lookAt(desk, waiting, now));
  places.current[key] = seats;

  const [opened, open] = useState<string | null>(null);
  const visited = useRef<typeof requested | null>(null);
  useEffect(() => {
    if (!view || requested.desk === undefined || visited.current === requested) return;
    // The lamp can be one refresh ahead of a room that is already open.
    const desk = deskOf(desks, requested.desk);
    if (requested.desk && !desk) return;
    visited.current = requested;
    replay.toNow();
    open(desk?.id ?? null);
    if (desk) {
      const chief = leads.find((one) => one === desk || teamOf(desks, one).includes(desk));
      if (chief) choose(chief.id);
    }
  }, [view, requested]);
  const needs = view ? needsAt(view.needs, at) : [];
  const find = (id: string | null) => deskOf(desks, id);
  const arrivals = useArrivals(view?.events, now);
  return {
    project,
    found,
    view,
    answer,
    since: from,
    now,
    at,
    replay,
    range: rangeOf(desks, since, now),
    leads,
    lead,
    choose,
    /** In their places, without the one that leads. */
    seats: seats.flatMap((id) => find(id) ?? []),
    others: members.filter(({ id }) => !seats.includes(id)),
    look: (desk: Desk) => lookAt(desk, needs, at),
    needs,
    reading,
    events: eventsUntil(view?.events ?? [], at),
    arrivals: replay.at === null ? arrivals : [],
    find,
    opened: find(opened) ?? null,
    open,
  };
}

export type DesksState = ReturnType<typeof useDesks>;

/** What was said at a desk. It is only asked for while somebody looks at it (ADR-0055). */
export function useDeskPage(project: Project, { agent, id }: Desk, since: string) {
  const url = `/projects/${project.id}/board/desks/${agent}/${encodeURIComponent(id)}`;
  return useResource(`${url} ${since}`, () => api.get<DeskPage>(url, { since }), FRESH, sameContent);
}
