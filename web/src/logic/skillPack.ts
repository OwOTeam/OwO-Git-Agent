import { useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { Pack, PackCheck, PackPlace, Project } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { useResource } from '../lib/useResource';
import { isCovered } from '../lib/windows';
import { useNextBatch } from './addedConsent';
import { useToolsQuestion } from './agentTools';
import { useGuide } from './guide';
import { useAction, useShell } from './shell';
import { useTools } from './tools';
import { useFamily } from './trees';

/** An empty id stands for all projects, as in the settings. */
const at = (project: string) => (project ? `?project=${encodeURIComponent(project)}` : '');

/**
 * Looks after the skill of the program whenever a project is opened. Old
 * copies get newer, and where nobody has decided yet, it asks. Closing the
 * question puts it off until the program is opened again.
 */
export function PackOffer({ project: shown }: { project: Project | undefined }) {
  const { home } = useFamily();
  const project = shown && home(shown);
  const { t } = useI18n();
  const { notify } = useShell();
  const { open } = useTools();
  const { page } = useGuide();
  const seen = useRef(new Set<string>());
  const pending = useNextBatch();
  const id = project && !pending && page === null && !seen.current.has(project.id) ? project.id : null;
  const { data } = useResource(id && `pack-check:${id}`, () => api.post<PackCheck>(`/skill-pack/check${at(id!)}`));
  useEffect(() => {
    if (!data || !project || seen.current.has(project.id)) return;
    if (data.updated) {
      // A copy that somebody committed is a file like any other.
      announce(project.id);
      notify({ tone: 'ok', title: t('pack.updated', { version: data.version }) });
    }
    if (!data.ask) {
      seen.current.add(project.id);
      return;
    }
    // Never on top of something else, such as the question about the logo.
    const ask = () => {
      if (isCovered()) return;
      clearInterval(timer);
      seen.current.add(project.id);
      open({ kind: 'pack', project });
    };
    const timer = setInterval(ask, 400);
    ask();
    return () => clearInterval(timer);
    // Only another answer is a reason to begin again, not a newer list of projects.
  }, [data, project?.id]);
  return null;
}

/** Where the skill is, for all projects or one, and what can be done about it. */
export function usePack(project: string) {
  const { t } = useI18n();
  const { notify, confirm, reloadProjects } = useShell();
  const { busy, run } = useAction();
  const pack = useResource(`pack:${project}`, () => api.get<Pack>(`/skill-pack${at(project)}`));

  /** `scope` is the project, or empty for all of them. */
  const change = (name: string, action: () => Promise<{ kept: string[] }>, title: string, scope = project) =>
    run(name, async () => {
      const { kept } = await action();
      if (scope) {
        announce(scope);
        await reloadProjects();
      }
      await pack.reload();
      if (kept.length) notify({ tone: 'ok', title: t('pack.kept'), detail: kept.join('\n'), stays: true });
      else notify({ tone: 'ok', title });
    });
  const everywhere = pack.data?.user.filter((place) => place.state !== 'missing') ?? [];
  /** What the user has written is kept, and the question says so. Behind a link, nothing is lost. */
  const agreed = (places: PackPlace[], what: 'replace' | 'remove') =>
    !places.some((place) => place.state === 'edited' && (what === 'replace' || !place.linked)) ||
    confirm({ title: t(`pack.${what}_ask`), lines: [t('pack.kept_hint')], confirm: t(`pack.${what}`), danger: true });

  return {
    pack,
    busy,
    /** One switch for all agents: links in the home folder, or none. */
    everywhere: everywhere.length > 0,
    switchEverywhere: async (on: boolean) => {
      const path = on ? '/skill-pack' : '/skill-pack/remove';
      const places = on ? (pack.data?.user.filter((place) => place.state === 'missing') ?? []) : everywhere;
      if (!on && !(await agreed(places, 'remove'))) return;
      const body = { folders: places.map((place) => place.folder) };
      const title = t(on ? 'pack.installed_everywhere' : 'pack.removed');
      await change('everywhere', () => (on ? api.put(path, body) : api.post(path, body)), title, '');
    },
    install: (folders: string[], replace = false) =>
      change(
        `install:${folders.join()}`,
        () => api.put(`/skill-pack${at(project)}`, { folders, replace }),
        t(project ? 'pack.installed_here' : 'pack.installed_everywhere'),
      ),
    replace: async (place: PackPlace) => {
      if (!(await agreed([place], 'replace'))) return;
      const body = { folders: [place.folder], replace: true };
      await change(`install:${place.folder}`, () => api.put(`/skill-pack${at(project)}`, body), t('pack.replaced'));
    },
    remove: async (place: PackPlace) => {
      if (!(await agreed([place], 'remove'))) return;
      const body = { folders: [place.folder] };
      await change(`remove:${place.folder}`, () => api.post(`/skill-pack/remove${at(project)}`, body), t('pack.removed'));
    },
  };
}

/** The question: for this project, for all of them, or not at all. */
export function usePackQuestion(project: Project, close: () => void) {
  const { t } = useI18n();
  const { saveSettings, changeProject, notify } = useShell();
  const { busy, run } = useAction();
  const [everywhere, setEverywhere] = useState(false);
  const [left, setLeft] = useState<string[]>([]);
  const here = usePack(project.id);
  const all = usePack('');
  const tools = useToolsQuestion();
  /** The skill is there, but an agent could not be connected. */
  const [installed, setInstalled] = useState(false);
  const { pack } = here;
  const places = (everywhere ? pack.data?.user : pack.data?.project) ?? [];
  const chosen = places.filter((place) => !left.includes(place.folder)).map((place) => place.folder);
  return {
    pack,
    everywhere,
    setEverywhere,
    places,
    isChosen: (place: PackPlace) => !left.includes(place.folder),
    toggle: ({ folder }: PackPlace) =>
      setLeft(left.includes(folder) ? left.filter((other) => other !== folder) : [...left, folder]),
    tools,
    installed,
    none: installed ? tools.missing.length === 0 : chosen.length === 0,
    installing: (here.busy ?? all.busy ?? tools.busy) !== null,
    busy: busy !== null,
    /** Two things that do not depend on each other. What failed can be tried again. */
    install: async () => {
      const skill = installed || (await (everywhere ? all : here).install(chosen));
      setInstalled(skill);
      const connected = await tools.connect();
      if (skill && connected) close();
    },
    /** Not in this project, or nowhere. */
    refuse: (nowhere: boolean) =>
      run('refuse', async () => {
        if (nowhere) {
          if (!await saveSettings({ offer_skill_pack: false })) return;
        } else await changeProject(project, { skill_pack: false });
        notify({ tone: 'ok', title: t(nowhere ? 'pack.refused' : 'pack.refused_here') });
        close();
      }),
  };
}
