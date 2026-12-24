import { useEffect, useState } from 'react';
import { api } from '../api/client';
import type { LogoChoice, Project, ProjectLogo } from '../api/types';
import { useResource } from '../lib/useResource';
import { useAction } from './shell';
import { useTools } from './tools';

/** Pictures do not change while the window is open, or only with a new choice. */
const pictures = new Map<string, Promise<string>>();

function loadPicture(project: string, path: string): Promise<string> {
  const key = `${project}\n${path}`;
  let picture = pictures.get(key);
  if (!picture) {
    picture = api.picture(`/projects/${project}/logo/picture`, { path });
    // A failure may be over next time.
    picture.catch(() => pictures.delete(key));
    pictures.set(key, picture);
  }
  return picture;
}

/** `null` while loading or if the file is no picture. */
export function usePicture(project: string, path: string | null): string | null {
  const [state, setState] = useState<{ path: string; source: string } | null>(null);
  useEffect(() => {
    if (!path) return;
    let current = true;
    loadPicture(project, path)
      .then((source) => current && setState({ path, source }))
      .catch(() => current && setState(null));
    return () => {
      current = false;
    };
  }, [project, path]);
  return state && state.path === path ? state.source : null;
}

export function useLogo(project: Project) {
  const key = `${project.id}:${JSON.stringify(project.logo)}`;
  return useResource(key, () => api.get<ProjectLogo>(`/projects/${project.id}/logo`));
}

/** Projects whose question was put off. It comes back with the next start. */
const later = new Set<string>();

/** Asks once which of several designs is the logo of the project. */
export function useLogoQuestion(project: Project | undefined, onChanged: () => Promise<void>) {
  const { busy, run } = useAction();
  const { tool } = useTools();
  const [, setClosed] = useState(0);
  const wanted = project && project.logo.kind === 'auto' && !later.has(project.id) ? project : undefined;
  const logo = useResource(wanted ? wanted.id : null, () => api.get<ProjectLogo>(`/projects/${wanted!.id}/logo`));
  // One question after the other: the one about the skill pack can be faster.
  if (!wanted || !logo.data?.undecided || tool) return null;
  const close = () => {
    later.add(wanted.id);
    setClosed((count) => count + 1);
  };
  return {
    project: wanted,
    candidates: logo.data.candidates,
    busy: busy !== null,
    close,
    choose: (choice: LogoChoice) =>
      run('logo', async () => {
        await api.put(`/projects/${wanted.id}`, { ...wanted, logo: choice });
        await onChanged();
      }),
  };
}

export type LogoQuestion = NonNullable<ReturnType<typeof useLogoQuestion>>;
