import { Check, CircleDashed, FolderSearch, Import } from 'lucide-react';
import type { ReactNode } from 'react';
import type { InterfaceId, Language, Project, Theme } from '../../api/types';
import { LANGUAGES, useI18n } from '../../i18n';
import { PAGES, useGuide, useReadiness, type CheckState } from '../../logic/guide';
import { useAddProjects } from '../../logic/projects';
import { useShell, type SettingsSection } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { TakeoverOffer } from '../takeover/Entries';
import { Tour } from './Tour';
import './guide.css';

interface Props {
  projects: Project[];
  sublimeMerge: boolean;
  onAdded: (projects: Project[]) => void;
}

/** The first start: how it looks, which projects, where things are, what is left. */
export function Guide({ projects, sublimeMerge, onAdded }: Props) {
  const { page, go, finish } = useGuide();
  switch (page) {
    case null:
      return null;
    case 'welcome':
      return <Welcome />;
    case 'projects':
      return <Projects projects={projects} sublimeMerge={sublimeMerge} onAdded={onAdded} />;
    case 'tour':
      return <Tour onDone={() => go('ready')} onSkip={() => go('ready')} />;
    case 'ready':
      return <Ready onFinish={finish} />;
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

const INTERFACES: InterfaceId[] = ['glass', 'classic'];
const THEMES: Theme[] = ['system', 'light', 'dark'];

function Welcome() {
  const { t, language } = useI18n();
  const { settings, saveSettings } = useShell();
  const { go } = useGuide();
  const { Choice, Views, names } = useKit();
  return (
    <Page title={t('guide.welcome')} next={t('common.next')} onNext={() => go('projects')}>
      <div className="guide-hello">
        <img src="/icon.svg" alt="" width={72} height={72} />
        <p>{t('guide.welcome_text')}</p>
      </div>
      <Choice label={t('settings.language')}>
        <select
          className={names.input}
          value={settings.language ?? language}
          aria-label={t('settings.language')}
          onChange={(event) => void saveSettings({ language: event.target.value as Language })}
        >
          {LANGUAGES.map(({ id, name }) => (
            <option key={id} value={id} lang={id}>
              {name}
            </option>
          ))}
        </select>
      </Choice>
      <Choice label={t('settings.theme')}>
        <Views
          label={t('settings.theme')}
          value={settings.theme}
          options={THEMES.map((id) => ({ id, label: t(`settings.theme_${id}`) }))}
          onChange={(id) => void saveSettings({ theme: id as Theme })}
        />
      </Choice>
      <Choice label={t('settings.interface')} hint={t('guide.interface_hint')}>
        <Views
          label={t('settings.interface')}
          value={settings.interface}
          options={INTERFACES.map((id) => ({ id, label: t(`settings.interface_${id}`) }))}
          onChange={(id) => void saveSettings({ interface: id as InterfaceId })}
        />
      </Choice>
    </Page>
  );
}

function Projects({ projects, sublimeMerge, onAdded }: Props) {
  const { t } = useI18n();
  const { go } = useGuide();
  const { Button, Card, Field, names } = useKit();
  const add = useAddProjects(onAdded);
  const left = add.found?.filter((item) => !item.added) ?? [];
  // Without a project there is nothing to show around.
  const next = () => go(projects.length ? 'tour' : 'ready');
  return (
    <Page title={t('guide.projects')} next={t('common.next')} quietNext={left.length > 0} onNext={next}>
      <p>{projects.length ? t('guide.projects_have', { count: projects.length }) : t('guide.projects_text')}</p>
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
          <input
            className={names.input}
            value={add.folder}
            spellCheck={false}
            placeholder="~/projects"
            onChange={(event) => add.setFolder(event.target.value)}
          />
        </Field>
        <Button type="submit" icon={FolderSearch} busy={add.busy === 'scan'} disabled={!add.folder.trim()}>
          {t('add.search')}
        </Button>
      </form>
      {add.empty && <TakeoverOffer folder={add.empty} />}
      {add.found && !add.empty && (
        <Card title={t('guide.found', { count: add.found.length })}>
          <ul className="guide-found">
            {add.found.map((item) => (
              <li key={item.path}>
                <label className={names.check}>
                  <input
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
          {left.length > 0 && (
            <Button kind="primary" busy={add.busy === 'add'} disabled={!add.chosen.size} onClick={() => void add.add()}>
              {t('guide.add', { count: add.chosen.size })}
            </Button>
          )}
        </Card>
      )}
    </Page>
  );
}

function Ready({ onFinish }: { onFinish: () => void }) {
  const { t } = useI18n();
  const { openSettings, settings, saveSettings } = useShell();
  const { names } = useKit();
  const state = useReadiness();
  const setUp = (section: SettingsSection) => () => {
    onFinish();
    openSettings(section);
  };
  return (
    <Page title={t('guide.ready')} next={t('guide.start')} onNext={onFinish}>
      <p>{t('guide.ready_text')}</p>
      <ul className="guide-checks">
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
