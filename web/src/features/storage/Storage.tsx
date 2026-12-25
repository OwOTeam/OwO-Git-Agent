import { ChevronRight, File, Folder, FolderTree, RefreshCw } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import type { Project, Storage as Counted, StorageKind, StorageLevel } from '../../api/types';
import { useI18n } from '../../i18n';
import { below, KINDS, wayTo } from '../../lib/storage';
import { useStorage } from '../../logic/storage';
import { useTools } from '../../logic/tools';
import { useKit } from '../../parts/kit';
import { Treemap } from './Treemap';
import './storage.css';

/** Of the largest files, before somebody asks for more. */
const FIRST_FILES = 8;

/** What a project takes up on the disk, and what does. Only looks. */
export function Storage({ project }: { project: Project }) {
  const { t, ago } = useI18n();
  const { Button, Loading, Note, Problem, names } = useKit();
  const { counted, level, error, open, counting, countAgain } = useStorage(project);
  const { data } = counted;
  if (!data) {
    return counted.error ? (
      <Problem error={counted.error} onRetry={counted.reload} />
    ) : (
      <Loading label={t('storage.counting')} />
    );
  }
  return (
    <div className="storage">
      {counted.error && !counting && <Problem error={counted.error} onRetry={() => void countAgain()} />}
      <Overview data={data} />
      {data.history_elsewhere && <Note>{t('storage.history_elsewhere')}</Note>}
      {data.skipped > 0 && <Note>{t('storage.skipped', { count: data.skipped })}</Note>}
      {error && <Problem error={error} onRetry={() => open('')} />}
      {level && <Look project={project} level={level} onOpen={open} />}
      <Largest files={data.largest} />
      <Worktrees project={project} trees={data.worktrees} />
      <div className="storage__end">
        <span className={names.muted}>{t('storage.counted', { ago: ago(data.counted_at) })}</span>
        <Button icon={RefreshCw} kind="quiet" busy={counting} onClick={() => void countAgain()}>
          {t('storage.again')}
        </Button>
      </div>
    </div>
  );
}

function Overview({ data }: { data: Counted }) {
  const { t, size, number, percent } = useI18n();
  const { Card, names } = useKit();
  const { disk } = data;
  const others = disk ? Math.max(0, disk.size - disk.free - data.size) : 0;
  const kinds = KINDS.filter((kind) => data.space[kind] > 0);
  return (
    <Card>
      <p className="storage__total">
        <strong>{size(data.size)}</strong>
        <span className={names.muted}>{t('storage.files', { count: data.files, number: number(data.files) })}</span>
      </p>
      {disk && (
        <>
          <Strip
            label={t('storage.disk')}
            all={disk.size}
            parts={[
              { id: 'project', value: data.size },
              { id: 'others', value: others },
            ]}
          />
          <p className="storage__disk">
            <span>
              <Key of="project" />
              {t('storage.disk_project', { share: percent(data.size, disk.size) })}
            </span>
            <span>
              <Key of="others" />
              {t('storage.disk_others', { size: size(others) })}
            </span>
            <span>
              <Key of="free" />
              {t('storage.disk_free', { free: size(disk.free), size: size(disk.size) })}
            </span>
          </p>
          <hr />
        </>
      )}
      <Strip label={t('storage.kinds')} all={data.size} parts={kinds.map((id) => ({ id, value: data.space[id] }))} />
      <dl className="storage__kinds">
        {kinds.map((kind) => (
          <div key={kind}>
            <dt>
              <Key of={kind} />
              {t(`storage.kind_${kind}`)}
            </dt>
            <dd>
              <strong>{size(data.space[kind])}</strong> {percent(data.space[kind], data.size)}
            </dd>
            <dd className={names.muted}>{t(`storage.kind_${kind}_text`)}</dd>
          </div>
        ))}
      </dl>
    </Card>
  );
}

/** The colour of a part, next to its name. */
const Key = ({ of }: { of: StorageKind | 'project' | 'others' | 'free' }) => (
  <i className="storage__key" data-of={of} aria-hidden />
);

interface StripProps {
  label: string;
  all: number;
  parts: { id: string; value: number }[];
}

/** One bar for the whole, divided into its parts. The words are next to it. */
function Strip({ label, all, parts }: StripProps) {
  return (
    <div className="strip" role="img" aria-label={label}>
      {parts.map(({ id, value }) => (
        <span key={id} data-of={id} style={{ width: `${(value / all) * 100}%` }} />
      ))}
    </div>
  );
}

function Look({ project, level, onOpen }: { project: Project; level: StorageLevel; onOpen: (path: string) => void }) {
  const { t, size, number, percent } = useI18n();
  const { Card, names } = useKit();
  const inside = (name: string) => onOpen(below(level.path, name));
  return (
    <Card title={t('storage.where')}>
      <nav className="storage__way" aria-label={t('storage.way')}>
        {['', ...wayTo(level.path)].map((path) => {
          const name = path.split('/').at(-1) || project.name;
          return path === level.path ? (
            <strong key={path} aria-current="location">
              {name}
            </strong>
          ) : (
            <span key={path}>
              <button type="button" onClick={() => onOpen(path)}>
                {name}
              </button>
              <ChevronRight size={14} aria-hidden />
            </span>
          );
        })}
        <span className={names.muted}>{size(level.size)}</span>
      </nav>
      {level.size > 0 && (
        <Treemap level={level} label={t('storage.chart', { name: level.path || project.name })} onOpen={inside} />
      )}
      <p className={names.muted}>{t('storage.colours')}</p>
      <ul className="storage__list" aria-label={t('storage.where')}>
        {level.entries.map((entry) => (
          <Line
            key={entry.name}
            icon={entry.folder ? <Folder size={16} aria-hidden /> : <File size={16} aria-hidden />}
            name={entry.name}
            note={entry.folder ? t('storage.files', { count: entry.files, number: number(entry.files) }) : undefined}
            onOpen={entry.folder ? () => inside(entry.name) : undefined}
            share={percent(entry.size, level.size)}
            size={size(entry.size)}
          >
            <Strip
              label={KINDS.filter((kind) => entry.space[kind] > 0)
                .map((kind) => t(`storage.kind_${kind}`))
                .join(', ')}
              all={level.size}
              parts={KINDS.filter((kind) => entry.space[kind] > 0).map((id) => ({ id, value: entry.space[id] }))}
            />
          </Line>
        ))}
        {level.rest_files > 0 && (
          <Line
            icon={null}
            name={t('storage.rest_files', { count: level.rest_files, number: number(level.rest_files) })}
            share={percent(level.rest, level.size)}
            size={size(level.rest)}
          />
        )}
      </ul>
    </Card>
  );
}

interface LineProps {
  icon: ReactNode;
  name: string;
  note?: string;
  size: string;
  share?: string;
  onOpen?: () => void;
  children?: ReactNode;
}

function Line({ icon, name, note, size, share, onOpen, children }: LineProps) {
  const { names } = useKit();
  return (
    <li>
      {icon}
      <span className="storage__name">
        {onOpen ? (
          <button type="button" onClick={onOpen}>
            {name}
          </button>
        ) : (
          <span>{name}</span>
        )}
        {note && <span className={names.muted}>{note}</span>}
      </span>
      <span className="storage__size">
        <strong>{size}</strong>
        {share && <span className={names.muted}>{share}</span>}
      </span>
      {children}
    </li>
  );
}

function Largest({ files }: { files: Counted['largest'] }) {
  const { t, size } = useI18n();
  const { Button, Card } = useKit();
  const [all, setAll] = useState(false);
  if (!files.length) return null;
  return (
    <Card title={t('storage.largest')}>
      <ol className="storage__list" aria-label={t('storage.largest')}>
        {(all ? files : files.slice(0, FIRST_FILES)).map(({ path, size: bytes, kind }) => (
          <Line key={path} icon={<Key of={kind} />} name={path} note={t(`storage.kind_${kind}`)} size={size(bytes)} />
        ))}
      </ol>
      {!all && files.length > FIRST_FILES && (
        <Button kind="quiet" onClick={() => setAll(true)}>
          {t('storage.all_files', { count: files.length })}
        </Button>
      )}
    </Card>
  );
}

function Worktrees({ project, trees }: { project: Project; trees: Counted['worktrees'] }) {
  const { t, size } = useI18n();
  const { Button, Card, names } = useKit();
  const tools = useTools();
  if (!trees.length) return null;
  return (
    <Card title={t('storage.worktrees')}>
      <p className={names.muted}>{t('storage.worktrees_text')}</p>
      <ul className="storage__list" aria-label={t('storage.worktrees')}>
        {trees.map((tree) => (
          <Line
            key={tree.path}
            icon={<Folder size={16} aria-hidden />}
            name={tree.path}
            note={t('storage.worktree_ignored', { size: size(tree.ignored) })}
            size={size(tree.size)}
          />
        ))}
      </ul>
      <div className={names.row}>
        <Button icon={FolderTree} onClick={() => tools.open({ kind: 'trees', project })}>
          {t('trees.manage')}
        </Button>
      </div>
    </Card>
  );
}
