import { Pencil, Trash2 } from 'lucide-react';
import { useCallback, useRef, useState } from 'react';
import type { Project, WikiPage } from '../../api/types';
import { useI18n } from '../../i18n';
import type { PageLink } from '../../lib/markdown';
import { showHeading } from '../../lib/wiki';
import { useFindable } from '../../logic/find';
import { useOnlinePictures } from '../../logic/onlinePictures';
import { useOpenFile } from '../../logic/openFile';
import { useWikiPart, useWikiText, type WikiState } from '../../logic/wiki';
import { useKit } from '../../parts/kit';
import { EditActions, Editor, Refused } from '../files/TextPane';
import { FindBar, FindLoading } from '../find/FindBar';
import { Prose } from '../preview/Prose';

interface Props {
  project: Project;
  state: WikiState;
  page: WikiPage;
}

/** A page as it is meant to be read. While editing, both are visible. */
export function PageView({ project, state, page }: Props) {
  const { t } = useI18n();
  const { Button, Problem, Tag, Views, names } = useKit();
  const text = useWikiText(project, state, page);
  const footer = useWikiPart(project, state, page.kind === 'footer' ? undefined : state.footer);
  const [renaming, setRenaming] = useState(false);
  /** Where only one of the two fits. */
  const [side, setSide] = useState('write');
  const area = useRef<HTMLDivElement>(null);
  const waiting = useFindable(area, { slot: 'wiki', fileKey: `${project.id}:${state.place}:${page.path}` });
  const online = useOnlinePictures();
  const openFile = useOpenFile();
  const { picture } = state;
  const load = useCallback((address: string) => picture(page.path, address), [picture, page.path]);
  const link = state.link(page.path);
  const follow = ({ page: target, name, anchor, file }: PageLink) => {
    if (file !== undefined) openFile(file, anchor);
    else if (target === null) state.startCreating(name);
    else if (target !== page.path) state.open(target);
    else showHeading(area.current, anchor);
  };
  const kind = page.format === 'html' ? 'html' : 'wiki';
  const { data, error } = text.file;
  if (error && !data) return <Problem error={error} onRetry={text.file.reload} />;
  if (!data) return <FindLoading target={waiting} />;
  const reading = (
    <div className="wiki-page__text" ref={text.editing ? area : undefined}>
      <Prose text={text.text ?? ''} kind={kind} load={load} online={online} figures link={link} onLink={follow} />
    </div>
  );
  return (
    <article className="wiki-page">
      <header className="file-page__head">
        <h2>{page.kind === 'sidebar' || page.kind === 'footer' ? t(`wiki.${page.kind}`) : page.title}</h2>
        {text.changed && <Tag tone="warning">{t('file.unsaved')}</Tag>}
        <div className="file-page__do">
          <EditActions state={text} project={project} path={page.path}>
            <Button kind="quiet" icon={Pencil} onClick={() => setRenaming(!renaming)}>
              {t('wiki.rename')}
            </Button>
            <Button kind="remove" icon={Trash2} busy={state.busy === 'delete'} onClick={() => void state.remove(page)}>
              {t('wiki.delete')}
            </Button>
          </EditActions>
        </div>
      </header>
      {renaming && !text.editing && <Rename state={state} page={page} onDone={() => setRenaming(false)} />}
      {page.format === 'html' && <p className={names.muted}>{t('wiki.html_hint')}</p>}
      <Refused state={text} />
      {text.editing ? (
        <>
          <div className="wiki-page__sides">
            <Views
              label={t('preview.views')}
              value={side}
              options={[
                { id: 'write', label: t('wiki.write') },
                { id: 'read', label: t('preview.preview') },
              ]}
              onChange={setSide}
            />
          </div>
          <div className="wiki-page__edit" data-side={side}>
            <Editor state={text} path={page.path} wrap />
            {reading}
          </div>
        </>
      ) : (
        <>
          <FindBar slot="wiki" sticky />
          <div className="find-scope" ref={area}>
            {reading}
            {footer.data && (
              <footer className="wiki-page__foot">
                <Prose
                  text={footer.data}
                  kind={state.footer!.format === 'html' ? 'html' : 'wiki'}
                  online={online}
                  figures
                  link={state.link(state.footer!.path)}
                  onLink={follow}
                />
              </footer>
            )}
          </div>
        </>
      )}
    </article>
  );
}

function Rename({ state, page, onDone }: { state: WikiState; page: WikiPage; onDone: () => void }) {
  const { t } = useI18n();
  const { Button, Field, names } = useKit();
  const [name, setName] = useState(page.path.replace(/\.(md|markdown)$/i, ''));
  return (
    <form
      className={names.stack}
      onSubmit={(event) => {
        event.preventDefault();
        void state.rename(page, name).then((done) => done && onDone());
      }}
    >
      <Field label={t('wiki.page_name')} hint={t('wiki.rename_hint')}>
        <input className={names.input} value={name} onChange={(event) => setName(event.target.value)} />
      </Field>
      <div className={names.row}>
        <Button type="submit" busy={state.busy === 'rename'} disabled={!name.trim() || name === page.path}>
          {t('wiki.rename')}
        </Button>
        <Button kind="quiet" onClick={onDone}>
          {t('common.cancel')}
        </Button>
      </div>
    </form>
  );
}
