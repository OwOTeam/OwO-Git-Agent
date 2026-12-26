import { useState } from 'react';
import { api } from '../api/client';
import type { TalkUsage } from '../api/types';
import { daysShown, today } from '../lib/calendar';
import type { Period } from '../lib/usage';
import { sameContent, useResource } from '../lib/useResource';

/** While the service reads, the numbers grow. Afterwards, a look now and then is enough. */
const SOON = 2000;
const LATER = 60_000;

function useTalks(key: string, query: { days: number } | { day: string }) {
  const [reading, setReading] = useState(false);
  const load = async () => {
    const offset = -new Date().getTimezoneOffset();
    const found = await api.get<TalkUsage>('/usage/talks', { ...query, offset });
    setReading(found.reading !== null);
    return found;
  };
  return useResource(key, load, reading ? SOON : LATER, sameContent);
}

/** What conversations outside of this program used: a year at a glance, and the period or the day that is looked at. */
export function useTalkUsage({ period, day }: { period: Period; day: string | null }) {
  const year = useTalks('talk-usage:year', { days: daysShown(today(-new Date().getTimezoneOffset())) });
  const shown = useTalks(`talk-usage:${day ?? period}`, day ? { day } : { days: period });
  return { year, shown };
}
