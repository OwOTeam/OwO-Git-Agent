import { Layers } from 'lucide-react';
import type { Project } from '../api/types';
import { useKit } from '../parts/kit';
import { ProjectLogo } from './pictures';

interface Props {
  projects: Project[];
  /** The words for the first choice, which stands for all projects and has the value `''`. */
  all: string;
  value: string;
  onChange: (project: string) => void;
  labelOf?: (project: Project) => string;
}

/**
 * Chooses one project by its logo and name. This is an ordinary select field, so
 * keys and screen readers work as everywhere. The style sheet lets the page draw
 * its list; a browser that cannot do this shows the names alone.
 */
export function ProjectSelect({ projects, all, value, onChange, labelOf = (project) => project.name }: Props) {
  const { names } = useKit();
  const chosen = projects.find((project) => project.id === value);
  const entry = (project: Project | undefined) => (
    <>
      {project ? <ProjectLogo project={project} size={20} /> : <Layers size={20} aria-hidden />}
      <span>{project ? labelOf(project) : all}</span>
    </>
  );
  return (
    <select
      className={`${names.input} project-select`}
      value={value}
      onChange={(event) => onChange(event.target.value)}
    >
      <button type="button">{entry(chosen)}</button>
      <option value="">{entry(undefined)}</option>
      {projects.map((project) => (
        <option key={project.id} value={project.id}>
          {entry(project)}
        </option>
      ))}
    </select>
  );
}
