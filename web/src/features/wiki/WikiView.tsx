import { BookOpen, CloudDownload, FilePlus2, Send, TriangleAlert } from 'lucide-react';
import type { Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { useWiki, type WikiState } from '../../logic/wiki';
import { useKit } from '../../parts/kit';
import { Contents } from './Contents';
import { PageView } from './PageView';
import { Toolbar } from './Toolbar';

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
  const { Button, Empty, Loading, Panes, Problem, names, useShowRight } = useKit();
  const showRight = useShowRight();
  const state = useWiki(project, status, refresh, onChanged);
  const { data, error } = state.wiki;
  const empty = data && !state.page && state.creating === null;
  const right = () => {
    if (!data) return null;
    if (state.creating !== null) return <NewPage state={state} />;
    if (state.page) return <PageView key={state.page.path} project={project} state={state} page={state.page} />;
    if (!data.here) {
      return (
        <Empty icon={BookOpen} title={t('wiki.not_here')}>
          <Button kind="primary" icon={CloudDownload} busy={state.busy === 'sync'} onClick={() => void state.sync()}>
            {t('wiki.get')}
          </Button>
        </Empty>
      );
    }
    return (
      <Empty icon={BookOpen} title={t('wiki.empty')}>
        <Button kind="primary" icon={FilePlus2} busy={state.busy === 'create'} onClick={() => void state.create('Home').then((ok) => { if (ok) showRight(); })}>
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
          <Toolbar state={state} />
          {error && !data && error.code !== 'not_on_github' && <Problem error={error} onRetry={state.wiki.reload} />}
          {error?.code === 'not_on_github' && <p className={names.muted}>{t('wiki.needs_github')}</p>}
          {state.wiki.loading && <Loading />}
          {data && (
            <>
              <Commit state={state} />
              {empty && right()}
              {data.here && (!empty || data.pages.length > 0) && <Contents key={`${project.id}:${state.place}`} project={project} state={state} />}
            </>
          )}
        </>
      }
      right={empty ? null : right()}
    />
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
