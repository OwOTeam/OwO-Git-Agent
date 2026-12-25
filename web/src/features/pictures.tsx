import type { LogoChoice, Project } from '../api/types';
import { useI18n } from '../i18n';
import { fileIcon } from '../lib/fileIcon';
import { useLogo, usePicture } from '../logic/logo';
import { iconAddress } from '../parts/FileIcon';

function Picture({ project, path, size }: { project: string; path: string; size: number }) {
  const source = usePicture(project, path);
  // Keeps its place while loading, so that nothing jumps.
  if (!source) return <span className="logo" style={{ width: size, height: size }} />;
  return <img className="logo" src={source} alt="" width={size} height={size} />;
}

/** The logo of a project, else its language, else its first letters. */
export function ProjectLogo({ project, size = 24 }: { project: Project; size?: number }) {
  const { data } = useLogo(project);
  if (data?.path) return <Picture project={project.id} path={data.path} size={size} />;
  return <LanguageLogo project={project} size={size} />;
}

function LanguageLogo({ project, size }: { project: Project; size: number }) {
  const { data } = useLogo(project);
  const icon = data?.language && fileIcon(`x.${data.language}`);
  if (icon && icon !== 'file') {
    return <img className="logo" src={iconAddress(icon)} alt="" width={size} height={size} />;
  }
  return (
    // The letters are drawn by the style sheet: they are a picture, not a part of the name.
    <span
      className="logo logo--letters"
      style={{ width: `${size / 16}rem`, height: `${size / 16}rem` }}
      data-letters={data && [...project.name].slice(0, 2).join('')}
      aria-hidden
    />
  );
}

interface ChoicesProps {
  project: Project;
  candidates: string[];
  value: LogoChoice;
  onChange: (choice: LogoChoice) => void;
}

/** All pictures side by side, on a light and a dark ground, with their place. */
export function LogoChoices({ project, candidates, value, onChange }: ChoicesProps) {
  const { t } = useI18n();
  const option = (choice: LogoChoice, checked: boolean, key: string, picture: React.ReactNode, text: string) => (
    <label key={key} className="logo-choice">
      <input type="radio" name="logo" checked={checked} onChange={() => onChange(choice)} />
      {picture}
      <span>{text}</span>
    </label>
  );
  return (
    <fieldset className="logo-choices">
      <legend className="visually-hidden sr">{t('logo.title')}</legend>
      {candidates.map((path) =>
        option(
          { kind: 'file', path },
          value.kind === 'file' && value.path === path,
          path,
          <span className="logo-choice__grounds">
            <Picture project={project.id} path={path} size={40} />
            <Picture project={project.id} path={path} size={40} />
          </span>,
          path,
        ),
      )}
      {option(
        { kind: 'language' },
        value.kind === 'language',
        'language',
        <span className="logo-choice__grounds logo-choice__grounds--single">
          <LanguageLogo project={project} size={40} />
        </span>,
        t('logo.language'),
      )}
    </fieldset>
  );
}
