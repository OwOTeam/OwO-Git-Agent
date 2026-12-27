import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { Alarm } from '../api/leaks';
import type { Project, RunPage } from '../api/types';
import { useI18n } from '../i18n';
import { desktop, tellOutside, type Asked, type TrayWords } from '../lib/desktop';
import { freshCommits, freshFailures, waitingFor } from '../lib/news';
import { leaveForTray } from '../lib/trayLeave';
import { hasUnsavedText } from '../lib/unsaved';
import { useDeskWords } from './deskWords';
import { useLamps } from './lamps';
import { useToDesks } from './openDesks';
import { usePlans } from './plans';
import { trayEntries, TrayLinks } from './tray';
import { useLeave } from './leaving';
import type { Workspace } from './Root';
import { useFetchEach } from './pull';
import { isOver } from './runs';
import { useShell } from './shell';
import { fetchableProjects } from './syncAvailability';
import { useTools } from './tools';
import { useUpdate } from './update';

/** While the window is hidden, the usual lists stand still. */
const HIDDEN_EVERY = 60_000;
const RUNS_EVERY = 120_000;
/** More than this at once is a list, not news. */
const MOST = 3;

/** Connects the page with the window around it: closing, the tray, and what happened meanwhile. */
export function DesktopLink({ workspace }: { workspace: Workspace }) {
  useWindow(workspace);
  useNews(workspace);
  useRunNews(workspace);
  useAlarms(workspace);
  return null;
}

function useWindow({ projects, summaries, refresh, reload, select }: Workspace) {
  const { t } = useI18n();
  const { settings, saveSettings, ask, question, consent, openSettings, notify } = useShell();
  const toDesks = useToDesks(select);
  const lamps = useLamps();
  const plans = usePlans().data;
  const { doing } = useDeskWords([]);
  const [links] = useState(() => new TrayLinks());
  const sent = useRef('');
  const fetchEach = useFetchEach();
  const { fresh } = useUpdate();
  const { keep_in_tray: keep } = settings;
  const leave = useLeave();
  const asking = useRef(false);
  useEffect(() => desktop?.setClosing(keep === null ? null : keep ? 'tray' : 'quit'), [keep]);

  const waiting = waitingFor([...summaries.values()]);
  const { ready, reason: fetchUnavailable } = fetchableProjects(t, projects, summaries);
  useEffect(() => {
    const now = Math.floor(Date.now() / 1000);
    const entries = trayEntries(t, projects, lamps, plans ?? [], (step) => doing(step, now, 'your_turn'), now);
    const words: TrayWords = {
      rows: links.update(entries),
      show: t('desktop.show'),
      fetch: t('desktop.fetch'),
      fetchUnavailable,
      quit: t('desktop.quit'),
      state: [
        waiting ? t('desktop.waiting', { count: waiting }) : t('desktop.calm'),
        fresh && t('update.found', { version: fresh }),
      ]
        .filter(Boolean)
        .join(' · '),
      waiting,
    };
    const next = JSON.stringify(words);
    if (sent.current === next) return;
    sent.current = next;
    desktop?.setTray(words);
  }, [waiting, fresh, fetchUnavailable, t, projects, lamps, plans, links]);

  const answer = async (asked: Asked) => {
    if (asked.type === 'tray') {
      const target = links.get(asked.id);
      if (!target || question || consent) return;
      if (hasUnsavedText()) {
        notify({ tone: 'attention', title: t('tray.unsaved') });
        return;
      }
      if (!leaveForTray()) return;
      if (target === 'usage') return openSettings('usage');
      const project = projects.find(({ id }) => id === target.project);
      if (project) toDesks(project, target.desk ?? null);
    } else if (asked.type === 'open') {
      await reload();
      select(asked.project);
    } else if (asked.type === 'fetch') {
      if (!ready.length) return;
      await fetchEach(ready);
      await refresh();
    } else if (asked.type === 'quit') {
      await leave();
    } else if (!asking.current) {
      asking.current = true;
      const reply = await ask({
        title: t('desktop.close_title'),
        lines: [t('desktop.close_text')],
        options: [
          { id: 'tray', label: t('desktop.keep'), hint: t('desktop.keep_hint') },
          { id: 'quit', label: t('desktop.quit'), hint: t('desktop.quit_hint') },
        ],
        confirm: t('desktop.close'),
        easy: true,
      });
      asking.current = false;
      if (!reply) return;
      const tray = reply.option === 'tray';
      await saveSettings({ keep_in_tray: tray });
      if (tray) desktop?.close('tray');
      else await leave();
    }
  };
  const latest = useRef(answer);
  latest.current = answer;
  useEffect(() => desktop?.onAsked((asked) => void latest.current(asked)), []);
}

/** Commits that arrived while nobody was looking. */
function useNews({ projects, summaries, select, refresh }: Workspace) {
  const { t } = useI18n();
  const { settings } = useShell();
  const before = useRef<Map<string, number> | null>(null);
  useEffect(() => {
    if (!summaries.size) return;
    const list = [...summaries.values()];
    const news = freshCommits(before.current, list);
    before.current = new Map(list.map((item) => [item.id, item.behind]));
    if (!settings.notify_commits || !news.length) return;
    const nameOf = (id: string) => projects.find((project) => project.id === id)?.name ?? id;
    if (news.length > MOST) return tellOutside(t('desktop.many_new', { count: news.length }));
    for (const { id, count } of news) tellOutside(nameOf(id), t('desktop.new_commits', { count }), () => select(id));
  }, [summaries, projects, select, settings.notify_commits, t]);

  const hidden = useCallback(() => {
    if (document.visibilityState === 'hidden') void refresh();
  }, [refresh]);
  useEffect(() => {
    const timer = setInterval(hidden, HIDDEN_EVERY);
    return () => clearInterval(timer);
  }, [hidden]);
}

/** Secrets that were pushed. The service leaves this to the window, if there is one. */
function useAlarms({ summaries, select }: Workspace) {
  const { language } = useI18n();
  const tools = useTools();
  const due = Boolean(desktop) && [...summaries.values()].some((item) => item.leaks.due);
  const tell = async () => {
    // Taken by somebody else meanwhile, or not reachable: the next look tries it again.
    const alarms = await api.post<Alarm[]>('/leaks/alarms', { language }).catch(() => []);
    for (const { project: id, title, text } of alarms) {
      const show = async () => {
        select(id);
        const { projects } = await api.get<{ projects: Project[] }>('/projects');
        const project = projects.find((item) => item.id === id);
        if (project) tools.open({ kind: 'leaks', project });
      };
      tellOutside(title, text, () => void show().catch(() => undefined), true);
    }
  };
  const latest = useRef(tell);
  latest.current = tell;
  useEffect(() => {
    if (due) void latest.current();
  }, [due, summaries]);
}

/** Runs of GitHub Actions of the open project that fail. */
function useRunNews({ project, standings }: Workspace) {
  const { t } = useI18n();
  const { settings } = useShell();
  const id = project && standings.has(project.id) && settings.notify_ci ? project.id : null;
  const name = project?.name ?? '';
  useEffect(() => {
    if (!id) return;
    let unfinished = new Set<number>();
    const look = async () => {
      // Without a connection there is nothing to say, and the view of GitHub says why.
      const page = await api.get<RunPage>(`/projects/${id}/github/runs`).catch(() => null);
      if (!page) return;
      for (const run of freshFailures(unfinished, page.runs)) {
        tellOutside(t('desktop.run_failed', { name }), `${run.workflow} · ${run.title}`);
      }
      unfinished = new Set(page.runs.filter((run) => !isOver(run.state)).map((run) => run.id));
    };
    void look();
    const timer = setInterval(() => void look(), RUNS_EVERY);
    return () => clearInterval(timer);
  }, [id, name, t]);
}
