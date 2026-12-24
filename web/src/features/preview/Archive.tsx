import { ArrowLeft, LockKeyhole, PackageOpen } from 'lucide-react';
import { useMemo, useState, type FormEvent } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { compareArchives, worthListing, type ArchiveRow } from '../../lib/archive';
import { formatOf } from '../../lib/formats';
import { readText } from '../../lib/lines';
import { plainText, textDiff } from '../../lib/textDiff';
import { useArchive } from '../../logic/archive';
import { useContents, useFrom, type ChangedFile } from '../../logic/content';
import { FileIcon, FolderIcon } from '../../parts/FileIcon';
import { useKit, type Tone } from '../../parts/kit';
import { FileContent } from './FileContent';
import { FileProblem } from '../files/TooLarge';
import './archive.css';

const TONES: Record<ArchiveRow['type'], Tone> = {
  same: 'plain',
  changed: 'active',
  added: 'good',
  removed: 'problem',
  moved: 'plain',
  unknown: 'open',
};

interface Props {
  project: Project;
  file: ChangedFile;
}

/** What is in an archive, what changed in there, and each file of it. */
export default function Archive({ project, file }: Props) {
  const { t } = useI18n();
  const { Button, Empty, Loading, Views, names } = useKit();
  const archive = useArchive(project, file);
  const [everything, setEverything] = useState(false);
  const [chosen, setChosen] = useState<string | null>(null);
  const { data, error } = archive.sides;
  const both = Boolean(file.before && file.after);
  const rows = useMemo<ArchiveRow[]>(() => {
    const [before, after] = [data?.before?.listing, data?.after?.listing];
    // Half a comparison would call everything new.
    if (both) return before && after ? compareArchives(before.entries, after.entries) : [];
    const entries = worthListing((before ?? after)?.entries ?? []);
    return entries.map((entry) => ({
      path: entry.path,
      type: 'same',
      before: before ? entry : null,
      after: after ? entry : null,
    }));
  }, [data, both]);
  if (error?.detail === 'git-lfs') return <p className="preview-note">{t('preview.lfs')}</p>;
  if (error && !data) return <FileProblem {...{ project, file, error }} onRetry={archive.sides.reload} />;
  if (!data) return <Loading />;

  const row = rows.find((item) => item.path === chosen);
  const readable = [data.before, data.after].every((side) => !side || side.listing);
  const changes = rows.filter((item) => item.type !== 'same').length;
  const some = both && changes > 0 && changes < rows.length;
  const shown = some && !everything ? rows.filter((item) => item.type !== 'same') : rows;
  return (
    <div className="archive">
      {archive.asking.length > 0 && <Password key={archive.attempt} archive={archive} both={both} names={!readable} />}
      {readable && row && (
        <>
          <div className="archive__head">
            <Button kind="quiet" icon={ArrowLeft} onClick={() => setChosen(null)}>
              {t('archive.back')}
            </Button>
            <strong>{row.path}</strong>
          </div>
          <Inside project={project} file={file} row={row} attempt={archive.attempt} both={both} />
        </>
      )}
      {readable && !row && (
        <>
          <div className="preview-bar">
            <span role="status">
              {both && t(changes ? 'preview.changes' : 'archive.no_changes', { count: changes })}
              {both && ' · '}
              {t('archive.files', { count: rows.length })}
            </span>
            {some && (
              <Views
                label={t('archive.which')}
                value={everything ? 'all' : 'changes'}
                options={[
                  { id: 'changes', label: t('archive.only_changes') },
                  { id: 'all', label: t('archive.all') },
                ]}
                onChange={(next) => setEverything(next === 'all')}
              />
            )}
          </div>
          {rows.length === 0 && <Empty icon={PackageOpen} title={t('archive.empty')} />}
          <ul className="archive__list" aria-label={t('archive.list')} hidden={!shown.length}>
            {shown.map((item) => (
              <Entry key={item.path} row={item} compared={both} onOpen={() => setChosen(item.path)} />
            ))}
          </ul>
          {(data.before?.listing?.truncated || data.after?.listing?.truncated) && (
            <p className={names.muted}>{t('archive.truncated')}</p>
          )}
        </>
      )}
    </div>
  );
}

function Entry({ row, compared, onOpen }: { row: ArchiveRow; compared: boolean; onOpen: () => void }) {
  const { size, t } = useI18n();
  const { Tag, names } = useKit();
  const { before, after, path, type } = row;
  const cut = path.lastIndexOf('/') + 1;
  const entry = (after ?? before)!;
  const sizes = [before, after].flatMap((side) => (side ? [size(side.size)] : []));
  return (
    <li>
      <button type="button" disabled={entry.folder} onClick={onOpen}>
        {entry.folder ? <FolderIcon name={path.slice(cut)} open={false} /> : <FileIcon path={path} />}
        <span className="archive__name">
          <span>
            <span className={names.muted}>{path.slice(0, cut)}</span>
            {path.slice(cut)}
          </span>
          {type === 'moved' && <small>{t('archive.moved_from', { path: before!.path })}</small>}
        </span>
        {compared && type !== 'same' && <Tag tone={TONES[type]}>{t(`archive.${type}`)}</Tag>}
        {entry.locked && !entry.folder && <LockKeyhole size={14} role="img" aria-label={t('archive.locked_file')} />}
        {!entry.folder && <span className="archive__size">{[...new Set(sizes)].join(' → ')}</span>}
      </button>
    </li>
  );
}

/** Kept only in the memory of this window. */
function Password({
  archive,
  both,
  names: hidden,
}: {
  archive: ReturnType<typeof useArchive>;
  both: boolean;
  names: boolean;
}) {
  const { t } = useI18n();
  const { Button, Card, Field, names } = useKit();
  const [password, setPassword] = useState('');
  const { asking, wrong } = archive;
  // One of two versions is open already, so the other one has its own.
  const which = both && asking.length === 1 ? `archive.password_${asking[0]!}` : 'archive.password';
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (password) archive.unlock(password);
  };
  return (
    <Card>
      <form className="archive__password" onSubmit={submit}>
        <p>{t(hidden ? 'archive.locked_names' : 'archive.locked')}</p>
        <Field label={t(which)} hint={t('archive.memory')}>
          <input
            type="password"
            className={names.input}
            value={password}
            autoComplete="off"
            aria-invalid={wrong || undefined}
            onChange={(event) => setPassword(event.target.value)}
          />
        </Field>
        {wrong && <p role="alert">{t('archive.wrong')}</p>}
        <Button kind="primary" type="submit" icon={LockKeyhole} disabled={!password}>
          {t('archive.unlock')}
        </Button>
      </form>
    </Card>
  );
}

interface InsideProps extends Props {
  row: ArchiveRow;
  attempt: number;
  /** The archive itself has two versions. */
  both: boolean;
}

/** One file of the archive, shown like any other file of the project. */
function Inside({ project, file, row, attempt, both }: InsideProps) {
  const { t } = useI18n();
  const inner = useMemo<ChangedFile>(
    () => ({
      path: row.path,
      before: file.before && row.before ? { ...file.before, entry: row.before.path } : null,
      after: file.after && row.after ? { ...file.after, entry: row.after.path } : null,
      version: `${file.version}:${attempt}`,
    }),
    [file, row, attempt],
  );
  if (formatOf(row.path) === 'archive') return <p className="preview-note">{t('archive.nested')}</p>;
  return (
    <FileContent project={project} file={inner}>
      <Text project={project} file={inner} type={both ? row.type : 'same'} />
    </FileContent>
  );
}

/** Git knows nothing about these files, so they are compared here. */
function Text({ project, file, type }: Props & { type: ArchiveRow['type'] }) {
  const { t, size } = useI18n();
  const { Diff, Empty, Loading, names } = useKit();
  const contents = useContents(project, file);
  const { before = null, after = null } = contents.data ?? {};
  const read = useFrom([before, after], async () => {
    const [old, fresh] = await Promise.all(
      [before, after].map(async (blob) => blob && readText(await blob.arrayBuffer())),
    );
    const one = fresh ?? old;
    if (one === null || one === undefined || (before && old === null) || (after && fresh === null)) return null;
    if (typeof old === 'string' && typeof fresh === 'string') {
      return old === fresh ? plainText(file.path, fresh) : textDiff(file.path, old, fresh);
    }
    return plainText(file.path, one, type === 'added' || type === 'removed' ? type : 'context');
  });
  if (contents.error) return <FileProblem {...{ project, file }} error={contents.error} onRetry={contents.reload} />;
  if (!contents.data || read.loading) return <Loading />;
  if (read.data) return <Diff diff={read.data} />;
  const sizes = [before, after].flatMap((blob) => (blob ? [size(blob.size)] : []));
  return (
    <Empty icon={PackageOpen} title={t('file.binary')}>
      <p className={names.muted}>{[...new Set(sizes)].join(' → ')}</p>
    </Empty>
  );
}
