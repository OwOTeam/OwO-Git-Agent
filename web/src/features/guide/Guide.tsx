import { Check, CircleDashed, FolderSearch, Import, MapPin, RefreshCw, Settings } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { PAGES, useGuide, useReadiness, type CheckState } from '../../logic/guide';
import { projectStep, useAddProjects, type AddProjects } from '../../logic/projects';
import { useShell, type SettingsSection } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { FolderField } from '../FolderField';
import { ProjectChoices } from './ProjectChoices';
import { Film } from './film/Film';
import { Tour } from './Tour';
import './guide.css';

interface Props {
  projects: Project[];
  sublimeMerge: boolean;
  onAdded: (projects: Project[]) => void;
}

/** The first start: a film about what one can do, which projects, what is left, and where things are if somebody asks. */
export function Guide({ projects, sublimeMerge, onAdded }: Props) {
  const { page } = useGuide();
  switch (page) {
    case null:
      return null;
    case 'welcome':
    case 'film':
    case 'more':
      return <Film hasProjects={projects.length > 0} />;
    case 'projects':
    case 'tour':
    case 'ready':
      return <Steps projects={projects} sublimeMerge={sublimeMerge} onAdded={onAdded} />;
  }
}

/** Keep the folder and the selection through the second step, including its optional tour. */
function Steps({ projects, sublimeMerge, onAdded }: Props) {
  const { page, leaveTour, finish } = useGuide();
  const add = useAddProjects(onAdded);
  if (page === 'tour') return <Tour projects={projects} onLeave={leaveTour} />;
  if (page === 'ready') return <Ready hasProjects={projects.length > 0} onFinish={finish} />;
  return <Projects projects={projects} sublimeMerge={sublimeMerge} add={add} />;
}

/** Every page can be left, and says how far it is. */
function Page({ title, actions, children }: { title: string; actions: ReactNode; children: ReactNode }) {
  const { t } = useI18n();
  const { Button, Window, names } = useKit();
  const { page, finish } = useGuide();
  const at = PAGES.indexOf(page!) + 1;
  return (
    <Window
      title={title}
      stays
      onClose={finish}
      footer={
        <>
          <span className={`${names.muted} guide-place`}>{t('guide.place', { at, of: PAGES.length })}</span>
          <Button kind="quiet" onClick={finish}>
            {t('guide.skip')}
          </Button>
          {actions}
        </>
      }
    >
      {children}
    </Window>
  );
}

function Projects({ projects, sublimeMerge, add }: Omit<Props, 'onAdded'> & { add: AddProjects }) {
  const { t } = useI18n();
  const { go, stopped } = useGuide();
  const { Button, IconButton, Field, names } = useKit();
  const next = () => go('ready');
  const step = projectStep(add.folder, add.found, projects.length > 0);
  const busy = add.busy !== null;
  const actions = step === 'next' ? (
    <Button kind="primary" disabled={busy} onClick={next}>{t('common.next')}</Button>
  ) : (
    <>
      <Button disabled={busy} onClick={next}>{t('guide.not_now')}</Button>
      {step === 'add' ? (
        <Button kind="primary" busy={busy} disabled={!add.chosen.size} onClick={() => void add.add()}>
          {t('guide.add', { count: add.chosen.size })}
        </Button>
      ) : (
        <Button kind="primary" icon={FolderSearch} busy={busy} disabled={step === 'later'} onClick={() => void add.scan()}>
          {t('guide.search_projects')}
        </Button>
      )}
    </>
  );
  return (
    <Page title={t('guide.projects')} actions={actions}>
      <p>{projects.length ? t('guide.listed', { count: projects.length }) : t('guide.projects_text')}</p>
      {stopped && <p className={names.muted}>{t('film.stopped', { chapter: t(`film.${stopped}`) })}</p>}
      {sublimeMerge && (
        <div className={names.row}>
          <Button icon={Import} busy={add.busy === 'sublime'} disabled={add.busy === 'add'} onClick={() => void add.importSublime()}>
            {t('add.sublime_button')}
          </Button>
        </div>
      )}
      <form
        className="guide-scan"
        onSubmit={(event) => {
          event.preventDefault();
          if (!busy && step === 'find') void add.scan();
        }}
      >
        <Field label={t('add.folder')} hint={t('guide.drag')}>
          <FolderField data-focus value={add.folder} placeholder="~/projects" onText={add.setFolder} onPick={add.pick} />
        </Field>
        {!!add.found?.length && add.folder.trim() && (
          <IconButton icon={RefreshCw} label={t('guide.search_projects')} busy={busy} onClick={() => void add.scan()} />
        )}
      </form>
      <ProjectChoices state={add} />
    </Page>
  );
}

function Ready({ hasProjects, onFinish }: { hasProjects: boolean; onFinish: () => void }) {
  const { t } = useI18n();
  const { openSettings, settings, saveSettings } = useShell();
  const { Button, names } = useKit();
  const { go, showAround } = useGuide();
  const state = useReadiness();
  const setUp = (section: SettingsSection) => () => {
    onFinish();
    openSettings(section);
  };
  return (
    <Page
      title={t('guide.ready')}
      actions={
        <>
          <Button onClick={() => go('projects')}>{t('film.back')}</Button>
          <Button kind="primary" onClick={onFinish}>{t('guide.start')}</Button>
        </>
      }
    >
      <p>{t('guide.ready_text')}</p>
      <ul className="guide-checks">
        {/* Without a project there is nothing to show around. */}
        {hasProjects && (
          <li>
            <span className="guide-checks__text">
              <strong>{t('guide.tour')}</strong>
              <span className={names.muted}>{t('guide.around_text')}</span>
            </span>
            <Button icon={MapPin} onClick={() => showAround()}>
              {t('guide.around')}
            </Button>
          </li>
        )}
        <Item state={state.name} title={t('guide.name')} text={state.person || t('guide.name_text')} />
        <Item
          state={state.signing}
          title={t('guide.signing')}
          text={t('guide.signing_text')}
          onSetUp={setUp('signing')}
        />
        <Item state={state.ai} title={t('guide.ai')} text={t('guide.ai_text')} onSetUp={setUp('models')} />
        <li>
          <span className="guide-checks__text">
            <strong>{t('settings.online_pictures')}</strong>
            <span className={names.muted}>{t('settings.online_pictures_hint')}</span>
          </span>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            aria-label={t('settings.online_pictures')}
            checked={settings.online_pictures}
            onChange={(event) => void saveSettings({ online_pictures: event.target.checked })}
          />
        </li>
      </ul>
    </Page>
  );
}

interface ItemProps {
  state: CheckState;
  title: string;
  text: string;
  onSetUp?: () => void;
}

function Item({ state, title, text, onSetUp }: ItemProps) {
  const { t } = useI18n();
  const { Button, Tag, names } = useKit();
  const ready = state === 'ready';
  return (
    <li>
      <span className="guide-checks__text">
        <strong>{title}</strong>
        <span className={names.muted}>{text}</span>
      </span>
      {state !== 'unknown' && (
        <Tag tone={ready ? 'good' : 'open'} icon={ready ? Check : CircleDashed}>
          {t(ready ? 'guide.done' : 'guide.later')}
        </Tag>
      )}
      {!ready && onSetUp && <Button icon={Settings} onClick={onSetUp}>{t('guide.set_up')}</Button>}
    </li>
  );
}
