import type { Visit } from '../api/visits';

export interface VisitGroup {
  key: string;
  last: Visit;
  active: boolean;
  today: number;
  minimum: boolean;
  steps: Visit[];
}

/** Never combine actions with different explanations, results or next steps. */
function sameAction(a: Visit, b: Visit) {
  return a.tool === b.tool && a.project === b.project && a.operation === b.operation &&
    a.refused === b.refused && a.ended === b.ended && a.why === b.why &&
    a.elsewhere?.folder === b.elsewhere?.folder && a.elsewhere?.place === b.elsewhere?.place;
}

/** The service gives the latest first. Keep that order within each agent and each activity state. */
export function visitGroups(visits: Visit[], now = new Date()): VisitGroup[] {
  const groups = new Map<string, VisitGroup>();
  const day = now.toDateString();
  const today = (stamp: string) => new Date(stamp).toDateString() === day;
  // domain/visits.rs keeps 200 lines in memory, numbering them from zero.
  const truncated = visits.length === 200 && visits.every((visit) => visit.id > 0 && today(visit.first));
  for (const visit of visits) {
    const key = visit.name === null ? `connection:${visit.connection}` : `name:${visit.name}`;
    let group = groups.get(key);
    if (!group) {
      group = { key, last: visit, active: false, today: 0, minimum: truncated, steps: [] };
      groups.set(key, group);
    }
    group.active ||= visit.now;
    if (today(visit.last)) {
      // For a line spanning midnight we know only the first and last times.
      const spans = !today(visit.first);
      group.today += spans ? 1 : visit.count;
      group.minimum ||= spans && visit.count > 2;
    }
    const previous = group.steps.at(-1);
    if (previous && sameAction(previous, visit)) {
      previous.count += visit.count;
      previous.failed += visit.failed;
      if (Date.parse(visit.first) < Date.parse(previous.first)) previous.first = visit.first;
    } else {
      group.steps.push({ ...visit });
    }
  }
  return [...groups.values()].sort((a, b) => Number(b.active) - Number(a.active));
}
