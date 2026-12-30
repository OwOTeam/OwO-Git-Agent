import { useEffect } from 'react';
import type { Card, Issue, Project, Run, RunJob } from '../api/types';
import { useI18n } from '../i18n';
import { useFamily } from './trees';

const NAME = 'owo-handover';
/** A description of somebody else can be very long. */
const MOST_LETTERS = 8000;

/** Work that begins somewhere else, such as at a card, and goes to an agent. */
export interface Handover {
  /** For a new task. */
  text?: string;
  /** One that is there already, only to be shown. */
  task?: string;
  /** Moves to "in progress" when the work begins. */
  card?: Card;
}

const waiting = new Map<string, Handover>();

export const wantsHandover = (project: string) => waiting.has(project);

/** The view of tasks takes it from here, and may not even be open yet. */
export function handOver(project: Project, handover: Handover) {
  waiting.set(project.id, handover);
  dispatchEvent(new CustomEvent(NAME, { detail: project.id }));
}

export function takeHandover(project: string): Handover | undefined {
  const found = waiting.get(project);
  waiting.delete(project);
  return found;
}

export function useHandover(project: string, run: () => void) {
  useEffect(() => {
    const listen = (event: Event) => {
      if ((event as CustomEvent<string>).detail === project) run();
    };
    addEventListener(NAME, listen);
    return () => removeEventListener(NAME, listen);
  }, [project, run]);
}

/** Writes down for the agent what the user would otherwise have to copy. */
export function useWork(shown: Project) {
  const { t } = useI18n();
  // Tasks belong to the project, whichever of its folders is open.
  const project = useFamily().home(shown);
  return {
    card: (card: Card) => {
      const steps = card.open_steps.map((step) => `- ${step}`).join('\n');
      const text = [card.title, card.note, steps && `${t('board.open_steps')}:\n${steps}`].filter(Boolean).join('\n\n');
      handOver(project, { text, card });
    },
    run: (run: Run, jobs: RunJob[], branch: string | null) => {
      const failed = jobs.filter((job) => job.state === 'failed').map((job) => `- ${job.name} (${job.id})`);
      const lines = [
        t('work.run', { title: run.title }),
        t('work.run_facts', { workflow: run.workflow, number: run.number, branch: run.branch ?? '', commit: run.commit.slice(0, 8) }),
        failed.length > 0 && `${t('work.run_jobs')}\n${failed.join('\n')}`,
        run.branch !== branch && t('work.run_other', { branch: run.branch ?? '' }),
        t('work.run_how'),
      ];
      handOver(project, { text: lines.filter(Boolean).join('\n\n') });
    },
    issue: (issue: Pick<Issue, 'number' | 'title'> & { body: string }) => {
      const body = issue.body.trim();
      const cut = body.length > MOST_LETTERS ? `${body.slice(0, MOST_LETTERS)}…` : body;
      const quoted = cut && `${t('work.issue_words')}\n\n${cut.replace(/^/gm, '> ')}`;
      handOver(project, { text: [t('work.issue', { number: issue.number, title: issue.title }), quoted].filter(Boolean).join('\n\n') });
    },
  };
}
