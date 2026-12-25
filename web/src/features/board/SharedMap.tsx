import { ChevronRight, ChevronsDownUp, FileText, GitBranch, NotebookPen } from 'lucide-react';
import type { ReactNode } from 'react';
import { useI18n } from '../../i18n';
import { isHelper } from '../../lib/actors';
import { keyOf } from '../../lib/bonds';
import { KINDS, type Shared } from '../../lib/shared';
import type { FileBox, FolderBox } from '../../lib/sharedFolders';
import type { BoardState } from '../../logic/board';
import { cardTitle } from '../../logic/cardWords';
import type { MapState } from '../../logic/talkMap';
import { FolderIcon } from '../../parts/FileIcon';
import { useKit } from '../../parts/kit';
import { TalkBox } from './TalkBox';

const ICONS = { card: NotebookPen, branch: GitBranch, file: FileText };
/** Files that conversations clash on are named in front of their folder, so that folding it does not hide them. */
const MOST_CLASHES = 3;

/** The conversations on the left, and what connects them on the right: tasks, branches and files. */
export function SharedMap({ state, map }: { state: BoardState; map: MapState }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { others, files, talks } = map;
  const known = new Set([...others, files].flatMap((one) => one.talks));
  const conversations = talks.actors.filter((actor) => !isHelper(actor));
  const connected = conversations.filter((actor) => known.has(keyOf(actor)));
  if (!others.length && !files.files.length) return <p className={names.muted}>{t('talks.shared_none')}</p>;
  return (
    <div className="talk-shared">
      <ul className="talk-shared__list" aria-label={t('talks.part_talks')}>
        {connected.map((actor) => (
          <li key={keyOf(actor)}>
            <TalkBox actor={actor} map={map} />
          </li>
        ))}
        {conversations.length > connected.length && (
          <li className={names.muted}>{t('talks.shared_others', { count: conversations.length - connected.length })}</li>
        )}
      </ul>
      <div className="talk-shared__list">
        {KINDS.filter((kind) => kind !== 'file').map((kind) => {
          const things = others.filter((one) => one.kind === kind);
          return things.length ? (
            <section key={kind} aria-label={t(`talks.shared_${kind}`)}>
              <h2>{t(`talks.shared_${kind}`)}</h2>
              <ul className="talk-shared__list">
                {things.map((thing) => (
                  <li key={thing.id}>
                    <SharedThing thing={thing} state={state} />
                  </li>
                ))}
              </ul>
            </section>
          ) : null;
        })}
        {files.files.length > 0 && <Files map={map} state={state} />}
      </div>
    </div>
  );
}

function Files({ map, state }: { map: MapState; state: BoardState }) {
  const { t, number } = useI18n();
  const { Button, names } = useKit();
  const { files, isAnyOpen, foldFolders } = map;
  return (
    <section aria-label={t('talks.shared_file')}>
      <div className="talk-shared__head">
        <h2>
          {t('talks.shared_file')} <span className={names.muted}>{number(files.files.length)}</span>
        </h2>
        {isAnyOpen && (
          <Button kind="quiet" icon={ChevronsDownUp} onClick={foldFolders}>
            {t('tree.fold_all')}
          </Button>
        )}
      </div>
      <Inside box={files} map={map} state={state} />
    </section>
  );
}

/** What is in a folder: folders with files in them, and files. */
function Inside({ box, map, state }: { box: FolderBox; map: MapState; state: BoardState }) {
  const { t } = useI18n();
  const { Button } = useKit();
  return (
    <ul className="talk-shared__list talk-shared__files" aria-label={box.id || undefined}>
      {box.inside.map((one: FileBox) => (
        <li key={`${one.kind} ${one.id}`}>
          {one.kind === 'folder' ? <SharedFolder box={one} map={map} /> : <SharedThing thing={one} state={state} below={box.id} />}
          {one.kind === 'folder' && one.open && <Inside box={one} map={map} state={state} />}
        </li>
      ))}
      {box.unshown > 0 && (
        <li className="talk-shared__all">
          <Button onClick={() => map.list(box.id)}>{t('talks.shared_all', { count: box.files.length })}</Button>
        </li>
      )}
    </ul>
  );
}

/** Its arrow unfolds it here, and its name lists everything in it. */
function SharedFolder({ box, map }: { box: FolderBox; map: MapState }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { id, name, open, files, talks, clashes } = box;
  const values = { files: t('talks.shared_files', { count: files.length }), talks: t('talks.shared_count', { count: talks.length }) };
  return (
    <div className="shared-thing shared-folder" data-box={open ? undefined : `folder ${id}`} data-open={open || undefined} data-clash={clashes.length > 0 || undefined}>
      <button
        type="button"
        className="shared-folder__fold"
        aria-expanded={open}
        aria-label={t(open ? 'talks.shared_close' : 'talks.shared_open', { path: id })}
        onClick={() => map.toggleFolder(box)}
      >
        <ChevronRight size={16} aria-hidden data-open={open || undefined} />
      </button>
      <FolderIcon name={id} open={open} />
      <span>
        <button type="button" className={`shared-folder__name ${names.mono}`} title={id} onClick={() => map.list(id)}>
          {name}
        </button>
        <span className={names.muted}>{t('talks.shared_inside', values)}</span>
        {clashes.length > 0 && <span className="shared-thing__clash">{t('talks.shared_clashes', { count: clashes.length })}</span>}
        {!open &&
          clashes.slice(0, MOST_CLASHES).map((file) => (
            <span key={file.id} className={`shared-folder__clash ${names.mono}`} title={file.id}>
              {file.id.slice(id.length + 1)}
            </span>
          ))}
      </span>
    </div>
  );
}

interface ThingProps {
  thing: Shared;
  state: BoardState;
  /** The folder that is open around it. */
  below?: string;
}

function SharedThing({ thing: { kind, id, talks, clashing }, state, below }: ThingProps) {
  const { t } = useI18n();
  const { names } = useKit();
  const Icon = ICONS[kind];
  const card = kind === 'card' && state.board?.cards.find((one) => one.id === id);
  let name: ReactNode = <span className={names.mono}>{below ? id.slice(below.length + 1) : id}</span>;
  if (card) {
    name = (
      <button type="button" className="actor__name" onClick={() => state.open(id)}>
        {cardTitle(card, t)}
      </button>
    );
  }
  return (
    <div className="shared-thing" data-box={`${kind} ${id}`} data-clash={clashing.length > 0 || undefined}>
      <Icon size={16} aria-hidden />
      <span>
        {name}
        <span className={names.muted}>{t('talks.shared_count', { count: talks.length })}</span>
        {clashing.length > 0 && <span className="shared-thing__clash">{t('talks.clash')}</span>}
      </span>
    </div>
  );
}
