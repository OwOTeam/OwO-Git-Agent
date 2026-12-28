import { api } from '../api/client';
import type { Contributors, Project, Status } from '../api/types';
import { clock, today } from '../lib/calendar';
import { useChanged } from '../lib/changed';
import { sameContent, useResource, type Resource } from '../lib/useResource';

/** Counts in the history switch do not depend on the clock. Only the chart needs local weeks. */
export function useLocalWeeks(project: Project, status: Status, counted: Resource<Contributors>) {
  const local = clock();
  const utc = local.zone === 'UTC';
  const weeks = useResource(
    utc ? null : JSON.stringify([project.id, status.head, local]),
    () => api.get<Contributors>(`/projects/${project.id}/contributors`, local),
    0,
    sameContent,
  );
  useChanged(project.id, weeks.reload);
  return utc ? counted : weeks;
}

/** arrange works on calendar dates, represented by midnight UTC. */
export const chartDay = () => Date.parse(today(clock().offset));
