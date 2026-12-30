import { createContext, useCallback, useContext, useMemo, useRef, useState, type ReactNode } from 'react';
import { api, follow, toApiError, type ApiError } from '../api/client';
import type { Forecast } from '../api/forecast';
import type { Tree } from '../api/trees';
import type { AssistEvent, FileDiff, Project, Settings } from '../api/types';
import { useI18n } from '../i18n';
import { timeFor, withNew, without, type Notice } from '../lib/notices';
import { inTurn } from '../lib/inTurn';
import { changed, type Change } from '../lib/newest';
import { oneByOne } from '../lib/oneByOne';
import { needsPermission } from '../lib/permissions';
import { announceUsage } from '../lib/changed';
import { countDeed } from '../lib/deeds';
import { tellOutside } from '../lib/desktop';
import type { Consent } from './consent';
import { holdSpinner, markStep, useWaitingAfter } from './waiting';

export type { Notice };

export interface Question {
  title: string;
  lines: string[];
  /** Names of what is affected, such as files. */
  items?: string[];
  /** What would happen, in several lists. */
  groups?: { title: string; items: string[] }[];
  diff?: FileDiff;
  /** What it will do, tried out beforehand, and in which project. */
  stashAction?: 'stash' | 'unstash';
  forecast?: Forecast;
  project?: Project;
  /** What helps instead if the branch only takes pull requests. Offered next to that rule. */
  detour?: { label: string; run: () => void };
  confirm: string;
  /** For actions that take something away. */
  danger?: boolean;
  caution?: boolean;
  /** Nothing can get lost, so Return agrees. Otherwise it cancels. */
  easy?: boolean;
  /** A text to enter. */
  input?: { label: string; value: string; placeholder?: string; hint?: string; lines?: number; optional?: boolean };
  /** One of several ways. The first is chosen at the start. */
  options?: { id: string; label: string; hint?: string }[];
}

/** What the user entered and chose. */
export interface Answer {
  text: string;
  option: string;
}

export const SECTIONS = ['general', 'models', 'usage', 'signing', 'skills', 'mcp', 'board', 'permissions', 'feedback', 'about'] as const;
export type SettingsSection = (typeof SECTIONS)[number];
export const settingsLabel = (section: SettingsSection) =>
  section === 'skills' ? 'skills.tab' : section === 'feedback' ? 'feedback.title' : `settings.${section}`;

type Failure = { project: string; operation: string };
type Action = string | { name: string; project: Project; operation: string };

export interface Shell {
  settings: Settings;
  saveSettings: (change: Change<Settings>) => Promise<boolean>;
  /** After another window has changed something that matters now. */
  reloadSettings: () => Promise<void>;
  notices: Notice[];
  /** Returns the number to dismiss it with. */
  notify: (notice: Omit<Notice, 'id'>) => number;
  dismiss: (id: number) => void;
  /** Unfolds the details of a message or folds them up. Meanwhile it does not go away. */
  unfold: (notice: Notice, open: boolean) => void;
  /** Reports a problem. With `again`, it offers to repeat what failed. */
  fail: (error: unknown, again?: () => void, context?: string | Failure) => number | undefined;
  /** Asks in a dialog and resolves to true if the user agrees. */
  confirm: (question: Question) => Promise<boolean>;
  /** The same with something to enter or choose. `null` means cancelled. */
  ask: (question: Question) => Promise<Answer | null>;
  question: (Question & { id: number; answer: (answer: Answer | null) => void }) | null;
  /** Saves something about a project, and shows it everywhere. */
  changeProject: (project: Project, change: Change<Project>) => Promise<void>;
  /** For something about a project that the service has saved by itself. */
  reloadProjects: () => Promise<void>;
  /** Asks whether a cloud model may see the code of a project. */
  consent: Consent | null;
  /** Runs what sends code to a cloud: asks for consent when it is needed. `null` means refused. */
  permit: <T>(project: Project, run: () => Promise<T>) => Promise<T | null>;
  /** Runs an AI feature: asks for consent first when it is needed. */
  assist: <T>(
    project: Project,
    feature: string,
    body: object,
    onText: (text: string) => void,
    signal?: AbortSignal,
    /** What the model looks up, and what it asks. */
    onEvent?: (event: AssistEvent) => void,
  ) => Promise<T | null>;
  section: SettingsSection | null;
  openSettings: (section: SettingsSection | null, target?: 'github') => void;
  settingsTarget?: 'github';
}

const Context = createContext<Shell | null>(null);

export function useShell(): Shell {
  const value = useContext(Context);
  if (!value) throw new Error('ShellProvider is missing');
  return value;
}

/** Fixed in the settings, not by trying again. */
const NEEDS_SETUP: Record<string, SettingsSection> = {
  ai_not_configured: 'models',
  ai_no_model: 'models',
  ai_key_missing: 'models',
  ai_key_rejected: 'models',
  chatgpt_signed_out: 'models',
  chatgpt_declined: 'models',
  git_signing: 'signing',
  gpg_not_found: 'signing',
  github_signed_out: 'signing',
  github_permission_missing: 'signing',
};

/** Likely to work a moment later. */
const PASSING = [
  'service_unreachable',
  'io_failed',
  'key_unreadable',
  'keyring_failed',
  'git_locked',
  'git_no_permission',
  'git_timeout',
  'git_network',
  'git_auth_failed',
  'ai_rate_limited',
  'ai_unavailable',
  'ai_unreachable',
  'ai_timeout',
  'ai_interrupted',
  'ai_empty_reply',
  'ai_bad_reply',
  'github_unreachable',
  'github_rate_limited',
  'market_unreachable',
  'market_failed',
  'update_unreachable',
  'update_incomplete',
];

interface Props {
  settings: Settings;
  onSettings: (settings: Settings) => void;
  onProjectChanged: () => Promise<void>;
  children: ReactNode;
}

export function ShellProvider({ settings, onSettings, onProjectChanged, children }: Props) {
  const { t, explain } = useI18n();
  const [notices, setNotices] = useState<Notice[]>([]);
  const [question, setQuestion] = useState<Shell['question']>(null);
  const [consent, setConsent] = useState<Shell['consent']>(null);
  // A second question must not take the place of the first one under the pointer.
  const [questions] = useState(() => oneByOne(setQuestion));
  const [consents] = useState(() => oneByOne(setConsent));
  const [{ section, settingsTarget }, setSettingsView] = useState<{ section: SettingsSection | null; settingsTarget?: 'github' }>({ section: null });
  const openSettings = useCallback((section: SettingsSection | null, target?: 'github') => {
    setSettingsView({ section, settingsTarget: target });
  }, []);
  const counter = useRef(0);

  const clocks = useRef(new Map<number, ReturnType<typeof setTimeout>>());
  const stopClock = useCallback((id: number) => {
    clearTimeout(clocks.current.get(id));
    clocks.current.delete(id);
  }, []);
  const dismiss = useCallback(
    (id: number) => {
      stopClock(id);
      setNotices((all) => without(all, id));
    },
    [stopClock],
  );
  const startClock = useCallback(
    (notice: Notice) => {
      const time = timeFor(notice);
      if (time !== null) clocks.current.set(notice.id, setTimeout(() => dismiss(notice.id), time));
    },
    [dismiss],
  );
  const unfold = useCallback(
    (notice: Notice, open: boolean) => {
      stopClock(notice.id);
      if (!open) startClock(notice);
      setNotices((all) => all.map((one) => (one.id === notice.id ? { ...one, open } : one)));
    },
    [startClock, stopClock],
  );

  const notify = useCallback(
    (said: Omit<Notice, 'id'>) => {
      const notice = { ...said, id: ++counter.current, shownAt: performance.now() };
      if (settings.notify_done && !notice.reserve) tellOutside(notice.title);
      setNotices((all) => withNew(all, notice));
      startClock(notice);
      return notice.id;
    },
    [startClock, settings.notify_done],
  );

  const fail = useCallback(
    (reason: unknown, again?: () => void, context?: string | Failure) => {
      const error: ApiError = toApiError(reason);
      if (error.code === 'cancelled') return undefined;
      const trace = error.traceId && t('common.trace', { id: error.traceId });
      const setup = needsPermission(error.code) ? 'permissions' : NEEDS_SETUP[error.code];
      const label = setup === 'permissions' ? 'permissions.open' : setup === 'models' ? 'ai.open_settings' : 'signing.open';
      const action = setup
        ? { label: t(label), run: () => openSettings(setup) }
        : again && PASSING.includes(error.code)
          ? { label: t('common.try_again'), retry: true, run: again }
          : undefined;
      return notify({
        tone: 'problem',
        title: error.code === 'ai_local_only' ? t('permissions.local') : explain(error),
        ...(typeof context === 'string' ? { note: context } : context),
        detail: [error.detail, trace].filter(Boolean).join('\n\n'),
        action,
      });
    },
    [explain, notify, openSettings, t],
  );

  const ask = useCallback(
    (next: Question) =>
      new Promise<Answer | null>((resolve) => {
        const release = holdSpinner();
        const asked = {
          ...next,
          id: ++counter.current,
          answer: (answer: Answer | null) => {
            questions.done(asked);
            release();
            resolve(answer);
          },
        };
        questions.add(asked);
      }),
    [questions],
  );
  const confirm = useCallback(async (next: Question) => (await ask(next)) !== null, [ask]);

  const changeProject = useCallback<Shell['changeProject']>(
    async (project, change) => {
      await inTurn(async () => {
        // What is on screen can be older, for example right after another answer.
        const { projects, trees } = await api.get<{ projects: Project[]; trees: Tree[] }>('/projects');
        // A further folder has the settings of its project, and is not on the list itself.
        const all = [...projects, ...trees.map((tree) => tree.project)];
        const now = all.find(({ id }) => id === project.id) ?? project;
        await api.put(`/projects/${project.id}`, changed(now, change));
      });
      await onProjectChanged();
    },
    [onProjectChanged],
  );

  const permit = useCallback<Shell['permit']>(
    async (project, run) => {
      try {
        return await run();
      } catch (reason) {
        const error = toApiError(reason);
        const agent = error.code === 'agent_consent_needed';
        if (!agent && error.code !== 'ai_consent_needed') throw error;
        const policy = await new Promise<Parameters<Consent['answer']>[0]>((resolve) => {
          const release = holdSpinner();
          const asked: Consent = {
            id: ++counter.current,
            project,
            provider: error.detail,
            agent,
            answer: (policy) => {
              consents.done(asked);
              release();
              resolve(policy);
            },
          };
          consents.add(asked);
        });
        if (!policy) return null;
        await changeProject(project, agent ? { agent_policy: 'allow' } : { ai_policy: policy });
        return policy === 'allow' ? run() : null;
      }
    },
    [changeProject, consents],
  );

  const assist = useCallback<Shell['assist']>(
    async (project, feature, body, onText, signal, onEvent) => {
      // Also what fails or is stopped can cost something.
      const run = () =>
        follow<never>(`/projects/${project.id}/assist/${feature}`, body, onText, signal, onEvent).finally(announceUsage);
      return permit(project, run);
    },
    [permit],
  );

  const saveSettings = useCallback(
    async (change: Change<Settings>) => {
      // Visible at once. If saving fails, the old value comes back.
      const next = changed(settings, change);
      onSettings(next);
      try {
        // Another window may have changed something else, such as a permission.
        await inTurn(async () => api.put<Settings>('/settings', changed(await api.get<Settings>('/settings'), change)));
        // The styles of both interfaces must not be loaded at the same time.
        if (next.interface !== settings.interface) location.reload();
        return true;
      } catch (error) {
        onSettings(settings);
        fail(error);
        return false;
      }
    },
    [fail, onSettings, settings],
  );
  const reloadSettings = useCallback(() => inTurn(async () => onSettings(await api.get<Settings>('/settings'))), [onSettings]);

  const value = useMemo<Shell>(
    () => ({
      settings,
      saveSettings,
      reloadSettings,
      notices,
      notify,
      dismiss,
      unfold,
      fail,
      confirm,
      ask,
      question,
      consent,
      changeProject,
      reloadProjects: onProjectChanged,
      permit,
      assist,
      section,
      openSettings,
      settingsTarget,
    }),
    [settings, saveSettings, reloadSettings, notices, notify, dismiss, unfold, fail, confirm, ask, question, consent,
      changeProject, onProjectChanged, permit, assist, section, openSettings, settingsTarget],
  );
  return <Context value={value}>{children}</Context>;
}

/** Tracks a running action, so that its button is busy and cannot run twice. */
export function useAction() {
  const { fail, dismiss } = useShell();
  const [active, setActive] = useState<{ name: string; at: number } | null>(null);
  const waiting = useWaitingAfter(active?.at ?? null);
  /** What still says that an action failed. */
  const failures = useRef(new Map<string, number>());
  const run = useCallback(
    /** `isDeed` is false for what loads by itself. */
    async (what: Action, action: () => Promise<unknown>, isDeed = true): Promise<boolean> => {
      const name = typeof what === 'string' ? what : what.name;
      const context = typeof what === 'string' ? undefined : { project: what.project.name, operation: what.operation };
      const key = typeof what === 'string' ? name : JSON.stringify([what.project.id, name, what.operation]);
      setActive({ name, at: markStep() });
      try {
        await action();
        if (isDeed) countDeed();
        // It worked now, so nobody should read that it did not.
        const failure = failures.current.get(key);
        if (failure !== undefined) dismiss(failure);
        failures.current.delete(key);
        return true;
      } catch (error) {
        const failure = fail(error, () => void run(what, action, isDeed), context);
        if (failure !== undefined) failures.current.set(key, failure);
        return false;
      } finally {
        setActive(null);
      }
    },
    [dismiss, fail],
  );
  return { busy: waiting ? null : (active?.name ?? null), run };
}
