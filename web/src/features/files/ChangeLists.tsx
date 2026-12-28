import { ChevronRight, Minus, Plus, Trash2 } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import type { FileChange, Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { canStage } from '../../lib/submodules';
import { filesIn } from '../../lib/tree';
import type { FilesView } from '../../logic/changedTree';
import { useChangeLists, type ChangePart } from '../../logic/changeLists';
import type { useChanges } from '../../logic/changes';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import { FilesViews } from './FilesViews';
import { PathRows } from './PathList';
import { NoPathMatches, PathSearch } from './PathSearch';

interface Props {
  project: Project;
  status: Status;
  changes: ReturnType<typeof useChanges>;
  onSelect: (path: string, staged: boolean) => void;
  /** The button that moves the whole part, or its matches during a search. */
  all: (part: ChangePart, searching: boolean) => ReactNode;
}

/** What is not staged and what is, as lists or in folders. Each of the two can be folded. */
export function ChangeLists({ project, status, changes, onSelect, all }: Props) {
  const { t } = useI18n();
  const { names } = useKit();
  const [query, setQuery] = useState('');
  const words = query.trim();
  const { view, show, parts, count, folders } = useChangeLists(project, status, changes, words);
  return (
    <div className="path-list" data-path-search-scope>
      <div className="change-head">
        <span className={names.muted}>{t('files.inside', { count })}</span>
        <FilesViews view={view} show={show} folders={folders} />
      </div>
      <PathSearch count={status.staged.length + status.unstaged.length} {...{ query, setQuery }} />
      {words && count === 0 && <NoPathMatches />}
      {parts.map((part) => (
        <Part key={part.id} {...{ part, view }} searching={!!words} onSelect={(file) => onSelect(file.path, part.id === 'staged')} all={all(part, !!words)} />
      ))}
    </div>
  );
}

interface PartProps {
  part: ChangePart;
  view: FilesView;
  onSelect: (file: FileChange) => void;
  all: ReactNode;
  searching: boolean;
}

function Part({ part, view, onSelect, all, searching }: PartProps) {
  const { t, number } = useI18n();
  const { names } = useKit();
  const { id, files, movableAt, selected, open, folders, menu } = part;
  const label = t(`changes.${id}`);
  const shared = { label, files, onSelect, menu, view, selected, folders };
  return (
    <section className="change-part">
      <div className="change-part__head">
        <h2>
          {/* What is chosen stays visible on the right, also when its list is folded. */}
          <button type="button" className="change-part__fold" aria-expanded={open} aria-current={(!open && selected !== null) || undefined} onClick={part.toggle}>
            <ChevronRight size={14} aria-hidden data-open={open || undefined} />
            <span>
              {label} <span className="change-part__count">{number(files.length)}</span>
            </span>
          </button>
        </h2>
        <Conflicts count={part.conflicts} />
        {files.length > 0 && all}
      </div>
      <Unfold>
        {open && (files.length > 0 ? (
          <PathRows
            {...shared}
            flock="changes"
            note={(file) => {
              const label = part.note(file);
              return label && <span className="change-part__partial">{label}</span>;
            }}
            folderMenu={part.folderMenu}
            actions={(file, tabIndex) => (
              <Actions part={part} path={file.path} canMove={id === 'staged' || canStage(file)} file={file} tabIndex={tabIndex} />
            )}
            folderActions={(path, tabIndex) => {
              const count = movableAt.get(path) ?? 0;
              return <Actions part={part} path={path} canMove={count > 0} tabIndex={tabIndex} matches={searching ? count : undefined} />;
            }}
            folderMark={(path) => <Conflicts count={part.conflictsAt.get(path) ?? 0} />}
          />
        ) : !searching && <p className={names.none}>{t('changes.none')}</p>)}
      </Unfold>
    </section>
  );
}

/** Files in conflict are listed in their own view. Here, somebody can see that they are missing. */
function Conflicts({ count }: { count: number }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  if (!count) return null;
  return (
    <Tag tone="warning" title={t('changes.in_conflict_hint')}>
      {t('changes.conflicts', { count })}
    </Tag>
  );
}

interface ActionsProps {
  part: ChangePart;
  path: string;
  file?: FileChange;
  canMove: boolean;
  matches?: number;
  tabIndex: number;
}

/** At the end of a row. Discarding a whole folder is one step further away, in its menu. */
function Actions({ part: { id, move, discard, movable, fixed }, path, file, canMove, matches, tabIndex }: ActionsProps) {
  const { t } = useI18n();
  const { IconButton } = useKit();
  const what = file ? 'file' : 'folder';
  const verb = id === 'staged' ? 'unstage' : 'stage';
  const label = matches === undefined ? t(`changes.${verb}_${what}`, { path }) : `${t(`changes.${verb}_matches`, { count: matches })} · ${path}`;
  return (
    <>
      {file && discard && (
        <span className="change-part__discard">
          <IconButton kind="remove" icon={Trash2} label={t('changes.discard_file', { path })} title={t('changes.discard')} tabIndex={tabIndex} onClick={() => void discard(file)} />
        </span>
      )}
      {canMove && (
        <IconButton icon={id === 'staged' ? Minus : Plus} label={label} title={fixed ?? label} disabled={Boolean(fixed)} tabIndex={tabIndex} onClick={() => void move(file ? [file] : filesIn(path, movable))} />
      )}
    </>
  );
}
