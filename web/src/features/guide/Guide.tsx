import { Check, CircleDashed, FolderSearch, Import, MapPin } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { PAGES, useGuide, useReadiness, type CheckState } from '../../logic/guide';
import { useAddProjects } from '../../logic/projects';
import { useShell, type SettingsSection } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';
import { FolderField } from '../FolderField';
import { Found } from '../Found';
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
  const { page, leaveTour, finish } = useGuide();
  switch (page) {
    case null:
      return null;
    case 'welcome':
    case 'film':
    case 'more':
      return <Film hasProjects={projects.length > 0} />;
    case 'projects':
      return <Projects projects={projects} sublimeMerge={sublimeMerge} onAdded={onAdded} />;
    case 'tour':
      return <Tour projects={projects} onLeave={leaveTour} />;
    case 'ready':
      return <Ready hasProjects={projects.length > 0} onFinish={finish} />;
  }
}

/** Every page can be left, and says how far it is. */
function Page({
  title,
  next,
  quietNext,
  onNext,
  children,
}: {
  title: string;
  next: string;
  /** Something on the page comes first. */
  quietNext?: boolean;
  onNext: () => void;
  children: ReactNode;
}) {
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
          <Button kind={quietNext ? undefined : 'primary'} onClick={onNext}>
            {next}
          </Button>
        </>
      }
    >
      {children}
    </Window>
  );
}

function Projects({ projects, sublimeMerge, onAdded }: Props) {
  const { t } = useI18n();
  const { go, stopped } = useGuide();
  const { Button, Card, Field, names } = useKit();
  const add = useAddProjects(onAdded);
  return (
    <Page title={t('guide.projects')} next={t('common.next')} quietNext={add.fresh > 0} onNext={() => go('ready')}>
      <p>{projects.length ? t('guide.projects_have', { count: projects.length }) : t('guide.projects_text')}</p>
      {stopped && <p className={names.muted}>{t('film.stopped', { chapter: t(`film.${stopped}`) })}</p>}
      {sublimeMerge && (
        <div className={names.row}>
          <Button icon={Import} busy={add.busy === 'sublime'} onClick={() => void add.importSublime()}>
            {t('add.sublime_button')}
          </Button>
        </div>
      )}
      <form
        className="guide-scan"
        onSubmit={(event) => {
          event.preventDefault();
          void add.scan();
        }}
      >
        <Field label={t('add.folder')} hint={t('guide.folder_hint')}>
          <FolderField value={add.folder} placeholder="~/projects" onText={add.setFolder} onPick={add.pick} />
        </Field>
        <Button type="submit" icon={FolderSearch} busy={add.busy === 'scan'} disabled={!add.folder.trim()}>
          {t('add.search')}
        </Button>
      </form>
      <Found state={add}>
        <Card>
          <ul className="guide-found" tabIndex={add.listFocus}>
            {add.found?.map((item) => (
              <li key={item.path}>
                <label className={names.check}>
                  <Tick
                    type="checkbox"
                    checked={item.added || add.chosen.has(item.path)}
                    disabled={item.added}
                    onChange={() => add.toggle(item.path)}
                  />
                  <span className="break-anywhere">{item.path}</span>
                </label>
              </li>
            ))}
          </ul>
          {add.fresh > 0 && (
            <Button kind="primary" busy={add.busy === 'add'} disabled={!add.chosen.size} onClick={() => void add.add()}>
              {t('guide.add', { count: add.chosen.size })}
            </Button>
          )}
        </Card>
      </Found>
    </Page>
  );
}

function Ready({ hasProjects, onFinish }: { hasProjects: boolean; onFinish: () => void }) {
  const { t } = useI18n();
  const { openSettings, settings, saveSettings } = useShell();
  const { Button, names } = useKit();
  const { showAround } = useGuide();
  const state = useReadiness();
  const setUp = (section: SettingsSection) => () => {
    onFinish();
    openSettings(section);
  };
  return (
    <Page title={t('guide.ready')} next={t('guide.start')} onNext={onFinish}>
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
        <Tag tone={ready ? 'active' : 'open'} icon={ready ? Check : CircleDashed}>
          {t(ready ? 'guide.done' : 'guide.later')}
        </Tag>
      )}
      {!ready && onSetUp && <Button onClick={onSetUp}>{t('guide.set_up')}</Button>}
    </li>
  );
}
