import { BookOpen, FilePlus2, FolderGit2, RefreshCw, Send, TriangleAlert } from 'lucide-react';
import type { Project, Status, WikiPlace } from '../../api/types';
import { useI18n } from '../../i18n';
import { useWiki, useWikiPart, type WikiState } from '../../logic/wiki';
import { useKit } from '../../parts/kit';
import { Prose } from '../preview/Prose';
import { PageView } from './PageView';

interface Props {
  project: Project;
  status: Status;
  refresh: () => Promise<void>;
  /** The list of projects or their settings changed. */
  onChanged: () => Promise<void>;
}

/** Reading and writing a wiki, up to the commit and the way to GitHub. */
export function WikiView({ project, status, refresh, onChanged }: Props) {
  const { t } = useI18n();
  const { Button, Empty, Loading, Panes, Problem, names } = useKit();
  const state = useWiki(project, status, refresh, onChanged);
  const { data, error } = state.wiki;
  const right = () => {
    if (!data) return null;
    if (state.creating !== null) return <NewPage state={state} />;
    if (state.page) return <PageView key={state.page.path} project={project} state={state} page={state.page} />;
    if (!data.here) {
      return (
        <Empty icon={BookOpen} title={t('wiki.not_here')}>
          <p className={names.muted}>{t('wiki.not_here_text')}</p>
        </Empty>
      );
    }
    return (
      <Empty icon={BookOpen} title={t('wiki.empty')}>
        <p className={names.muted}>{t('wiki.empty_text', { folder: data.folder || project.name })}</p>
        <Button kind="primary" icon={FilePlus2} busy={state.busy === 'create'} onClick={() => void state.create('Home')}>
          {t('wiki.create_home')}
        </Button>
      </Empty>
    );
  };
  return (
    <Panes
      rightKey={`${state.place}:${state.creating !== null ? '+' : state.page?.path}`}
      rightLabel={state.page?.title ?? t('tab.wiki')}
      left={
        <>
          <Source state={state} />
          {error && !data && error.code !== 'not_on_github' && <Problem error={error} onRetry={state.wiki.reload} />}
          {error?.code === 'not_on_github' && <p className={names.muted}>{t('wiki.needs_github')}</p>}
          {state.wiki.loading && <Loading />}
          {data && (
            <>
              <Commit state={state} />
              <Contents project={project} state={state} />
            </>
          )}
        </>
      }
      right={right()}
    />
  );
}

/** Which wiki, and how it stands with GitHub. */
function Source({ state }: { state: WikiState }) {
  const { t } = useI18n();
  const { Button, Field, Note, Views, names } = useKit();
  const { data } = state.wiki;
  const folders = data ? [...new Set([data.folder, ...data.folders])] : [];
  return (
    <div className={names.stack}>
      <Views
        label={t('wiki.source')}
        value={state.place}
        options={[
          { id: 'project', label: t('wiki.source_project') },
          { id: 'github', label: 'GitHub' },
        ]}
        onChange={(place) => state.setPlace(place as WikiPlace)}
      />
      {state.place === 'project' && folders.length > 1 && (
        <Field label={t('wiki.folder')}>
          <select className={names.input} value={data!.folder} onChange={(event) => void state.chooseFolder(event.target.value)}>
            {folders.map((folder) => (
              <option key={folder} value={folder}>
                {folder || t('wiki.whole_project')}
              </option>
            ))}
          </select>
        </Field>
      )}
      {state.place === 'github' && data && (
        <div className={names.row}>
          <Button icon={RefreshCw} busy={state.busy === 'sync'} onClick={() => void state.sync()}>
            {t(data.here ? 'wiki.sync' : 'wiki.get')}
          </Button>
          {(data.ahead > 0 || data.behind > 0) && (
            <span className={names.muted}>{t('wiki.apart', { ahead: data.ahead, behind: data.behind })}</span>
          )}
          {data.url && (
            <a href={data.url} target="_blank" rel="noreferrer">
              {t('hub.open_page')}
            </a>
          )}
        </div>
      )}
      {state.conflict && (
        <Note>
          {t('wiki.conflict')}{' '}
          <Button kind="quiet" icon={FolderGit2} busy={state.busy === 'project'} onClick={() => void state.openAsProject()}>
            {t('wiki.open_as_project')}
          </Button>
        </Note>
      )}
    </div>
  );
}

function Commit({ state }: { state: WikiState }) {
  const { t } = useI18n();
  const { Button, Card, Disclose, Field, names } = useKit();
  const { changed = [] } = state.wiki.data ?? {};
  if (!changed.length) return null;
  return (
    <Card title={t('wiki.changed', { count: changed.length })}>
      <form
        className={names.stack}
        onSubmit={(event) => {
          event.preventDefault();
          void state.commit();
        }}
      >
        <Disclose summary={t('wiki.show_changed')}>
          <ul>
            {changed.map((path) => (
              <li key={path} className={names.mono}>
                {path}
              </li>
            ))}
          </ul>
        </Disclose>
        <Field label={t('wiki.commit_message')}>
          <input className={names.input} value={state.message} onChange={(event) => state.setMessage(event.target.value)} />
        </Field>
        <div className={names.row}>
          <Button type="submit" kind="primary" icon={Send} busy={state.busy === 'commit'} disabled={!state.canCommit}>
            {t(state.place === 'github' ? 'wiki.commit_and_publish' : 'wiki.commit')}
          </Button>
        </div>
      </form>
    </Card>
  );
}

/** The list the authors wrote, if there is one, and always the list of all. */
function Contents({ project, state }: { project: Project; state: WikiState }) {
  const { t } = useI18n();
  const { Button, Disclose, Row, Rows, Tag, names, useShowRight } = useKit();
  const showRight = useShowRight();
  const sidebar = useWikiPart(project, state, state.sidebar);
  const open = (path: string) => {
    state.open(path);
    showRight();
  };
  if (!state.wiki.data?.here) return null;
  const all = (
    <Rows label={t('wiki.pages')}>
      {[...state.pages, ...[state.sidebar, state.footer].filter((page) => page !== undefined)].map((page) => (
        <Row
          key={page.path}
          current={page.path === state.page?.path && state.creating === null}
          title={page.kind === 'sidebar' || page.kind === 'footer' ? t(`wiki.${page.kind}`) : page.title}
          note={page.path.includes('/') ? page.path.slice(0, page.path.lastIndexOf('/')) : undefined}
          marks={state.isChanged(page.path) && <Tag tone="active">{t('wiki.page_changed')}</Tag>}
          onOpen={() => open(page.path)}
        />
      ))}
    </Rows>
  );
  return (
    <>
      <div className={names.row}>
        <Button
          icon={FilePlus2}
          onClick={() => {
            state.startCreating();
            showRight();
          }}
        >
          {t('wiki.new_page')}
        </Button>
      </div>
      {sidebar.data ? (
        <>
          <nav aria-label={t('wiki.contents')} className="wiki-contents">
            <Prose
              kind={state.sidebar!.format === 'html' ? 'html' : 'wiki'}
              text={sidebar.data}
              link={state.link(state.sidebar!.path)}
              onLink={(link) => {
                if (link.page) open(link.page);
                else {
                  state.startCreating(link.name);
                  showRight();
                }
              }}
            />
          </nav>
          <Disclose summary={t('wiki.all_pages', { count: state.pages.length })}>{all}</Disclose>
        </>
      ) : (
        state.pages.length > 0 && all
      )}
    </>
  );
}

function NewPage({ state }: { state: WikiState }) {
  const { t } = useI18n();
  const { Button, Card, Field, names } = useKit();
  const name = state.creating ?? '';
  return (
    <Card title={t('wiki.new_page')}>
      <form
        className={names.stack}
        onSubmit={(event) => {
          event.preventDefault();
          void state.create(name);
        }}
      >
        <Field label={t('wiki.page_name')} hint={t('wiki.page_name_hint')}>
          <input className={names.input} value={name} onChange={(event) => state.setName(event.target.value)} />
        </Field>
        {/\.html?$/i.test(name) && (
          <p className={names.muted}>
            <TriangleAlert size={14} aria-hidden /> {t('wiki.html_hint')}
          </p>
        )}
        <div className={names.row}>
          <Button type="submit" kind="primary" busy={state.busy === 'create'} disabled={!name.trim()}>
            {t('wiki.create')}
          </Button>
          <Button onClick={state.stopCreating}>{t('common.cancel')}</Button>
        </div>
      </form>
    </Card>
  );
}
