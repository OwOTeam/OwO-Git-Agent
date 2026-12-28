import { useMemo } from 'react';
import type { Desk, DeskDoing, DeskEvent, DeskNeed, DeskSpell, DeskWhy } from '../api/desks';
import type { JobCategory } from '../api/work';
import type { TaskSummary } from '../api/types';
import { useI18n } from '../i18n';
import { deskOf, lastSeen, type ItemLook, type SeatState } from '../lib/desks';
import { modelName } from '../lib/modelName';
import { momentText } from '../lib/moment';
import { namesFor, nicknameFor, type Nickname } from '../lib/nicknames';
import { AGENT_NAMES } from './agents';
import { talkName } from './cardWords';
import { taskCost, taskLabel } from './taskList';

/** Words that stand behind others begin small. By themselves they do not. */
const sentence = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** Everything a desk says, in the language of the user. */
export function useDeskWords(desks: Desk[], tasks?: ReadonlyMap<string, TaskSummary>) {
  const { t, span, language, money } = useI18n();
  /** Whole minutes: seconds would change all the time. In Chinese, a space as in “2 步” beside it. */
  const minutes = (seconds: number) => span(Math.max(60, Math.floor(seconds / 60) * 60)).replace(/(\d)(?=\p{Script=Han})/gu, '$1 ');

  /** A helper without a name is a helper. */
  const plain = (desk: Desk) => (desk.is_helper && !desk.title ? t('desks.helper') : talkName(desk, t));
  const time = (seconds: number) => momentText(seconds, Date.now() / 1000, language);
  const isShared = (desk: Desk) => desks.some((other) => other.id !== desk.id && plain(other) === plain(desk));
  /** Earlier desks claim their first-choice nickname first so newcomers never rename them. */
  const nicknames = useMemo(() => {
    const ordered = desks.toSorted((a, b) => (a.spells[0]?.from ?? Infinity) - (b.spells[0]?.from ?? Infinity) || a.id.localeCompare(b.id));
    const keyOf = (desk: Desk) => desk.before[0] ?? desk.id;
    const assigned = namesFor(ordered.map(keyOf));
    return new Map(ordered.map((desk) => [desk.id, assigned.get(keyOf(desk))!]));
  }, [desks]);
  const nick = (desk: Desk): Nickname => nicknames.get(desk.id) ?? nicknameFor(desk.before[0] ?? desk.id);
  /** With a time if another one is called the same. */
  const name = (desk: Desk) => {
    const seen = isShared(desk) ? lastSeen(desk) : null;
    return seen ? t(`desks.name_${seen.how}`, { name: plain(desk), time: time(seen.at) }) : plain(desk);
  };
  const nameOf = (id: string | null) => {
    const desk = deskOf(desks, id);
    return desk ? name(desk) : '';
  };
  const job = (category: JobCategory | null) => t(`desks.job_${category ?? 'helper'}`);
  const thing = (note: string, category: JobCategory | null) => note || job(category);
  const failure = (what: string, why: DeskWhy) => {
    if (!what) return sentence(t(`desks.why_${why}`));
    return why === 'unknown' ? t('desks.failed', { what }) : t('desks.failed_why', { what, why: t(`desks.why_${why}`) });
  };

  const doing = (one: DeskDoing, at: number, state?: SeatState): string => {
    switch (one.kind) {
      case 'runs':
        return one.note ? t('desks.does_runs', { what: one.note }) : t(`desks.does_runs_${one.category}`);
      case 'queues':
        return t('desks.does_queues', { what: thing(one.note, one.category) });
      case 'hands_out':
        return one.title ? t('desks.does_hands_out', { title: one.title }) : t('desks.does_hands_out_plain');
      case 'tells':
        return nameOf(one.whom) ? t('desks.does_tells', { whom: nameOf(one.whom) }) : t('desks.does_tells_plain');
      case 'waits_for':
        return one.count > 1 ? t('desks.does_waits_many', { count: one.count }) : t('desks.does_waits_for', { what: thing(one.note, one.category) });
      case 'silent':
        return t('desks.does_silent', { time: minutes(at - one.since) });
      case 'left':
        return t('desks.does_left', { count: one.steps });
      case 'broke':
        return failure(one.what, one.why);
      case 'asked_you':
        return t('desks.does_asked_you', { what: doing(one.about, at) });
      case 'asks':
        // A hook does not tell the question, and the records do so a moment later.
        return one.text ? t('desks.does_asks', { text: one.text }) : t('desks.does_asks_plain');
      case 'asked':
        // Now it waits for the user. Otherwise it is closed, or was not for the user.
        return one.text ? t(state === 'your_turn' ? 'desks.does_asks' : 'desks.does_asked', { text: one.text }) : '';
      case 'watches':
      case 'edits':
      case 'calls':
      case 'loads':
      case 'uses': {
        const { kind, ...values } = one;
        return t(`desks.does_${kind}`, values);
      }
      default:
        return t(`desks.does_${one.kind}`);
    }
  };
  return {
    language,
    name,
    nameOf,
    nick,
    isShared,
    /** Its part, its program and its model, as far as they are known. */
    task: (desk: Desk) => tasks?.get(desk.id),
    kind: ({ id, role, agent, model, is_helper }: Desk) => {
      const task = tasks?.get(id);
      return task?.route
        ? [role, taskLabel(task), taskCost(task, t, money), task.result && t('error.nothing_done')].filter(Boolean).join(' · ')
        : [role, is_helper ? t('desks.helper_of', { agent: AGENT_NAMES[agent] }) : AGENT_NAMES[agent], model && modelName(model)].filter(Boolean).join(' · ');
    },
    minutes,
    /** `09:05`, of a time in seconds, with the day if it was not today. */
    time,
    /** The same, never with the day. */
    clock: (seconds: number) => momentText(seconds, seconds, language),
    doing,
    /** The step it is at, or else what it does. */
    now: (spell: DeskSpell | null, at: number) => {
      if (!spell) return t('desks.does_nothing');
      const isAtWork = spell.state === 'working' && spell.step && spell.doing.kind !== 'silent' && spell.doing.kind !== 'waits_for';
      return isAtWork ? spell.step! : doing(spell.doing, at, spell.state);
    },
    need: (need: DeskNeed): string => {
      switch (need.why) {
        case 'question':
          return need.text || t('desks.does_asks_plain');
        case 'plan':
          return t('desks.does_shows_plan');
        case 'permission':
          return t('desks.does_wants_permission');
        case 'unanswered':
          return doing({ kind: 'asked_you', about: need.about }, need.from);
        case 'failed':
          return failure(need.what, need.cause);
        case 'long':
          return t('desks.need_long', { what: need.what || t('desks.job_other') });
        case 'clash':
          return t('desks.need_clash', { with: nameOf(need.with) });
      }
    },
    event: ({ kind, title }: DeskEvent) => (kind === 'handed_out' && title ? t('desks.event_handed_out_title', { title }) : t(`desks.event_${kind}`)),
    item: ({ item }: ItemLook) => thing(item.name, item.category),
    /** How long something took, or how long it probably still takes. */
    itemTime: ({ state, time, left, item }: ItemLook) => {
      if (time === null) return t('desks.item_unclear');
      if (state === 'waiting') return t('desks.item_waiting', { time: minutes(time) });
      if (state !== 'running') return time < 60 ? t('desks.item_short') : minutes(time);
      if (left === null) return t('desks.item_running', { time: minutes(time) });
      return t('desks.item_left', { left: minutes(left), usual: minutes(item.usual!) });
    },
    /** `3 done, 1 failed`. The marks say the same with their pictures. */
    tally: (items: ItemLook[]) =>
      (['done', 'failed', 'running', 'waiting', 'stopped', 'unclear'] as const)
        .map((state) => ({ state, count: items.filter((one) => one.state === state).length }))
        .filter(({ count }) => count > 0)
        .map(({ state, count }) => t(`desks.count_${state}`, { count }))
        .join(t('desks.and')),
  };
}

export type DeskWords = ReturnType<typeof useDeskWords>;
