import { api, toApiError, type Headers } from '../api/client';
import { rehearsed, type Forecast, type Plan } from '../api/forecast';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { sameContent } from '../lib/useResource';
import { useShell, type Question } from './shell';

/** Somebody else changes the project all the time. Then it is better to stop and say so. */
const TRIES = 4;

const sameResult = (a: Forecast, b: Forecast) =>
  a.rehearsal !== null && sameContent([a.rehearsal, a.to], [b.rehearsal, b.to]);

interface Wish<T> {
  plan: Plan;
  /** Can depend on what will happen. */
  question: Question | ((forecast: Forecast) => Question | Promise<Question>);
  /** Said instead of asking if there is nothing to do. */
  nothing?: string;
  /** Carries it out. The headers name the state in which the user agreed. */
  act: (headers: Headers) => Promise<T>;
}

/**
 * Everything that Git does because of the user goes this way: tried out in a
 * copy, shown, and carried out only after the user agreed. If something else
 * changed the project meanwhile, it starts from the beginning. Null if it was
 * not carried out.
 */
export function useRehearse() {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  return async <T>(project: Project, { plan, question, nothing, act }: Wish<T>): Promise<{ result: T } | null> => {
    let shown: Forecast | null = null;
    for (let round = 1; ; round++) {
      const forecast: Forecast = await api.post<Forecast>(`/projects/${project.id}/forecast`, plan);
      if (forecast.nothing) {
        notify({ tone: 'info', title: nothing ?? t('rehearse.nothing') });
        return null;
      }
      // What was agreed to has not become something else.
      if (!shown || !sameResult(shown, forecast)) {
        const { lines, ...rest } = typeof question === 'function' ? await question(forecast) : question;
        const again = shown ? [t('rehearse.changed')] : [];
        const stashAction = plan.does === 'stash' || plan.does === 'unstash' ? plan.does : undefined;
        if (!(await confirm({ ...rest, stashAction, lines: [...again, ...lines], forecast, project }))) return null;
      }
      try {
        return { result: await act(rehearsed(forecast.seen)) };
      } catch (reason) {
        if (toApiError(reason).code !== 'git_state_changed' || round === TRIES) throw reason;
        shown = forecast;
      }
    }
  };
}

/** The same for one project. */
export function useRehearsed(project: Project) {
  const rehearse = useRehearse();
  return <T>(wish: Wish<T>) => rehearse(project, wish);
}
