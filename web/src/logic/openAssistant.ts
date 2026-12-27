import { useEffect, useLayoutEffect } from 'react';
import type { Tree } from '../api/trees';
import type { Project } from '../api/types';
import type { Translate } from '../i18n';
import type { Shell } from './shell';
import { checkAnswers, stopAnswers } from './chatAnswers';

const NAME = 'owo-open-assistant';
let wanted: string | null = null;

export const wantsAssistant = (id: string) => wanted === id;

/** A notice can be clicked after the original folder has gone. Never add it back. */
function openAssistant(home: string, folder: string) {
  dispatchEvent(new CustomEvent(NAME, { detail: { home, folder } }));
}

export function chatNotices(
  home: Pick<Project, 'id' | 'name'>,
  folder: string,
  t: Translate,
  { notify, dismiss, fail }: Pick<Shell, 'notify' | 'dismiss' | 'fail'>,
) {
  return {
    fail: (error: unknown, away: boolean) => fail(error, undefined, away ? home.name : undefined),
    tell: (what: 'ready' | 'waiting') => {
      const id = notify({
        tone: what === 'ready' ? 'ok' : 'attention',
        title: t(`assistant.${what}`, { name: home.name }),
        action: { label: t('assistant.see'), run: () => openAssistant(home.id, folder) },
        stays: what === 'waiting',
      });
      return () => dismiss(id);
    },
  };
}

export function useChatProjects(projects: Project[], trees: Tree[], select: (id: string) => void) {
  useLayoutEffect(() => {
    checkAnswers(projects);
    const visit = (event: Event) => {
      const { home, folder } = (event as CustomEvent<{ home: string; folder: string }>).detail;
      if (!projects.some((item) => item.id === home)) return;
      wanted = trees.some((tree) => tree.parent === home && tree.project.id === folder) ? folder : home;
      select(wanted);
    };
    // Choose the folder before an already mounted frame handles the click.
    addEventListener(NAME, visit, true);
    addEventListener('pagehide', stopAnswers);
    return () => {
      removeEventListener(NAME, visit, true);
      removeEventListener('pagehide', stopAnswers);
    };
  }, [projects, trees, select]);
}

/** Opens once, whether the frame was already there or was just mounted. */
export function useOpenAssistant(id: string, show: () => void) {
  const opening = wantsAssistant(id);
  useEffect(() => {
    const open = () => {
      wanted = null;
      show();
    };
    const visit = () => {
      if (wantsAssistant(id)) open();
    };
    if (opening) open();
    addEventListener(NAME, visit);
    return () => removeEventListener(NAME, visit);
  }, [id, show, opening]);
}
