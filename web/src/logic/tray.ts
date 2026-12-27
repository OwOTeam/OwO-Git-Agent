import type { DeskDoing } from '../api/desks';
import type { LitDesk } from '../api/follow';
import type { Plan, PlanWindow, Project } from '../api/types';
import type { Translate } from '../i18n';
import type { TrayWords } from '../lib/desktop';
import type { Lit } from '../lib/lamps';
import { placesOf } from '../lib/pace';
import { periodName } from '../lib/plans';
import { AGENT_NAMES } from './agents';

type Destination = 'usage' | { project: string; desk?: string };
interface Entry {
  label: string;
  target: Destination | null;
}

const limits = { waits: 5, works: 8 };

/** Keep names and punctuation in their own direction, even in a menu without HTML. */
function short(text: string, size: number): string {
  const clean = text.replace(/\p{Bidi_Control}/gu, '').replace(/[\s\p{Cc}]+/gu, ' ').trim();
  const letters = Array.from(clean);
  const clipped = letters.length > size ? letters.slice(0, size - 1).join('') + '…' : clean;
  return /[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufeff]/u.test(clipped) ? `\u200e${clipped}\u200e` : clipped;
}

/** Never send the rest of a question, even when it would fit. */
function question(doing: DeskDoing): string | null {
  if (doing.kind === 'asked_you') return question(doing.about);
  if (doing.kind !== 'asks' && doing.kind !== 'asked') return null;
  const first = doing.text.trim().split(/[\r\n\u2028\u2029]/u, 1)[0] ?? '';
  return short(first.match(/^.*?(?:[。！？!?؟…]|\.(?=\s|$))/u)?.[0] ?? first, 40);
}

function quota(t: Translate, plans: Plan[], now: number): Entry[] {
  const rows: Entry[] = [];
  for (const { plan, windows } of placesOf(plans, now)) {
    const groups = new Map<string | null, PlanWindow[]>();
    for (const item of windows) {
      const group = groups.get(item.scope) ?? [];
      group.push(item);
      groups.set(item.scope, group);
    }
    for (const [scope, group] of groups) {
      const name = [short(plan.name, 24), scope && short(scope, 24)].filter(Boolean).join(' · ');
      const left = group.map((item) => {
        const period = periodName(t, item);
        const text = period ? t('tray.left', { name: period, left: item.left }) : `${item.left}%`;
        const tight = item.level === 'low' || ['tight', 'short'].includes(item.pace.mood);
        return tight ? text + t('tray.tight') : text;
      });
      rows.push({ label: t('lamps.line', { project: name, state: short(left.join(t('tray.join')), 70) }), target: 'usage' });
    }
  }
  return rows;
}

/** A lamp can stand for both a question and work at another desk. */
export function trayEntries(
  t: Translate,
  projects: Pick<Project, 'id' | 'name'>[],
  lamps: Lit[],
  plans: Plan[],
  describe: (doing: DeskDoing) => string,
  now: number,
): Entry[] {
  const names = new Map(projects.map(({ id, name }) => [id, short(name, 24)]));
  const active: (LitDesk & { project: string })[] = [];
  const counts = new Map<string, number>();
  for (const lamp of lamps) {
    const { project } = lamp;
    if (lamp.until !== null || !names.has(project)) continue;
    for (const desk of [lamp, ...(lamp.also ?? [])]) {
      if (desk.light === 'limit') continue;
      active.push({ ...desk, project });
      counts.set(project, (counts.get(project) ?? 0) + 1);
    }
  }
  active.sort((a, b) => a.since - b.since);
  const busiest = [...counts].sort((a, b) => b[1] - a[1])[0]?.[0];
  const rows: Entry[] = [];
  for (const light of ['waits', 'works'] as const) {
    const desks = active.filter((desk) => desk.light === light);
    if (!desks.length) continue;
    rows.push({ label: t(`tray.${light}`), target: null });
    for (const { project, id, agent, doing } of desks.slice(0, limits[light])) {
      const ask = question(doing);
      const what = () => {
        if (ask !== null) return t('desks.does_asks_plain');
        if (doing.kind === 'silent') return t('tray.silent');
        return short(describe(doing), 40);
      };
      const state = ask || t('tray.work', { agent: AGENT_NAMES[agent], doing: what() });
      const label = t('lamps.line', { project: names.get(project)!, state });
      rows.push({ label, target: light === 'waits' ? { project, desk: id } : { project } });
    }
    const count = desks.length - limits[light];
    if (count > 0 && busiest) rows.push({ label: t('tray.more', { count }), target: { project: busiest } });
  }
  const lines = quota(t, plans, now);
  if (lines.length) rows.push({ label: t('tray.quota'), target: null }, ...lines);
  return rows;
}

/** An open native menu can outlive a refresh. Never reuse a number for another destination. */
export class TrayLinks {
  private next = Date.now();
  private targets = new Map<number, Destination>();

  update(entries: Entry[]): TrayWords['rows'] {
    const known = new Map([...this.targets].map(([id, target]) => [JSON.stringify(target), id]));
    this.targets.clear();
    return entries.slice(0, 32).map(({ label, target }) => {
      if (!target) return { label, id: null };
      const key = JSON.stringify(target);
      const id = known.get(key) ?? this.next++;
      known.set(key, id);
      this.targets.set(id, target);
      return { label, id };
    });
  }

  get(id: number) {
    return this.targets.get(id);
  }
}
