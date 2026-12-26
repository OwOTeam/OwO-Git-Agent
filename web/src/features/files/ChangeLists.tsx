import { ChevronRight, Minus, Plus, Undo2 } from 'lucide-react';
import type { ReactNode } from 'react';
import type { FileChange, Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { canStage } from '../../lib/submodules';
import { filesIn } from '../../lib/tree';
import type { FilesView } from '../../logic/changedTree';
import { useChangeLists, type ChangePart } from '../../logic/changeLists';
import type { useChanges } from '../../logic/changes';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import { ChangedFolders } from './ChangedFolders';
import { FilesViews } from './FilesViews';

interface Props {
  project: Project;
  status: Status;
  changes: ReturnType<typeof useChanges>;
  onSelect: (path: string, staged: boolean) => void;
  /** The button that moves all files of a part at once. */
  all: (part: ChangePart) => ReactNode;
}

/** What is not staged and what is, as lists or in folders. Each of the two can be folded. */
export function ChangeLists({ project, status, changes, onSelect, all }: Props) {
  const { t } = useI18n();
  const { names } = useKit();
  const { view, show, parts, count, folders } = useChangeLists(project, status, changes);
  return (
    <>
      <div className="change-head">
        <span className={names.muted}>{t('files.inside', { count })}</span>
        <FilesViews view={view} show={show} folders={folders} />
      </div>
      {parts.map((part) => (
        <Part key={part.id} part={part} view={view} onSelect={(file) => onSelect(file.path, part.id === 'staged')} all={all(part)} />
      ))}
    </>
  );
}

interface PartProps {
  part: ChangePart;
  view: FilesView;
  onSelect: (file: FileChange) => void;
  all: ReactNode;
}

function Part({ part, view, onSelect, all }: PartProps) {
  const { t, number } = useI18n();
  const { Files, names } = useKit();
  const { id, files, selected, open, folders, menu } = part;
  const label = t(`changes.${id}`);
  const shared = { label, files, onSelect, menu };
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
      <Unfold className="change-part__in">
        {open &&
          (!files.length ? (
            <p className={names.none}>{t('changes.none')}</p>
          ) : view === 'list' ? (
            <Files {...shared} flock="changes" selected={selected} actions={(file) => <Actions part={part} files={[file]} path={file.path} />} />
          ) : (
            <ChangedFolders
              {...shared}
              folders={folders}
              folderMenu={part.folderMenu}
              actions={(file, tabIndex) => <Actions part={part} files={[file]} path={file.path} tabIndex={tabIndex} />}
              folderActions={(path, tabIndex) => <Actions part={part} files={filesIn(path, files)} path={path} folder tabIndex={tabIndex} />}
              folderMark={(path) => <Conflicts count={part.conflictsAt.get(path) ?? 0} />}
            />
          ))}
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
  files: FileChange[];
  /** Of the file or the folder. */
  path: string;
  folder?: boolean;
  tabIndex?: number;
}

/** At the end of a row. Discarding a whole folder is one step further away, in its menu. */
function Actions({ part: { id, move, discard }, files, path, folder, tabIndex }: ActionsProps) {
  const { t } = useI18n();
  const { IconButton } = useKit();
  const what = folder ? 'folder' : 'file';
  if (id === 'staged') {
    return <IconButton icon={Minus} label={t(`changes.unstage_${what}`, { path })} tabIndex={tabIndex} onClick={() => void move(files)} />;
  }
  return (
    <>
      {!folder && discard && (
        <IconButton icon={Undo2} label={t('changes.discard_file', { path })} tabIndex={tabIndex} onClick={() => void discard(files[0]!)} />
      )}
      {files.some(canStage) && (
        <IconButton icon={Plus} label={t(`changes.stage_${what}`, { path })} tabIndex={tabIndex} onClick={() => void move(files)} />
      )}
    </>
  );
}
