import { Check, Cloud, FileText, GitBranch, Package, Tag as TagIcon, type LucideIcon } from 'lucide-react';
import { forwardRef } from 'react';
import type { HistoryPicture, TouchedFile } from '../../api/types';
import { useI18n } from '../../i18n';
import { layoutGraph } from '../../lib/graph';
import { dotKeys, readNames, total, type Name } from '../../lib/rehearsal';
import { useKit } from '../../parts/kit';

const ROW = 32;
const LANE = 16;
/** More files than this are only counted. */
const MOST_FILES = 8;

const ICONS: Record<Name['kind'], LucideIcon> = { branch: GitBranch, remote: Cloud, tag: TagIcon, stash: Package };

interface Props {
  picture: HistoryPicture;
  /** Commits that stand out, because something happens to them. */
  marked: ReadonlySet<string>;
  /** The commit that files end in. */
  target?: string;
  /** Files are part of the picture, before or after. */
  files: boolean;
  label: string;
}

/** Files that are not staged, files that are, and commits: from left to right the way of a change. */
export const Stage = forwardRef<HTMLDivElement, Props>(function Stage({ picture, marked, target, files, label }, ref) {
  const { t } = useI18n();
  const { Tag } = useKit();
  const rows = layoutGraph(picture.dots);
  const keys = dotKeys(picture);
  const names = readNames(picture);
  const lanes = Math.max(1, ...rows.map((row) => row.width));
  const x = (column: number) => column * LANE + LANE / 2;
  return (
    <div className="stage-frame" ref={ref} role="group" aria-label={label} data-files={files || undefined}>
      {files && (
        <>
          <Files title={t('rehearse.unstaged')} files={picture.unstaged} count={total(picture.unstaged_total, picture.unstaged)} />
          <Files title={t('rehearse.staged')} files={picture.staged} count={total(picture.staged_total, picture.staged)} goes="commit" />
        </>
      )}
      <div className="stage-history">
        <h4>{t('rehearse.history')}</h4>
        <div className="stage-rows">
          <svg width={lanes * LANE} height={rows.length * ROW} aria-hidden data-fade>
            {rows.map((row, at) => {
              const [top, middle, bottom] = [at * ROW, at * ROW + ROW / 2, (at + 1) * ROW];
              const line = (key: string, x1: number, y1: number, x2: number, y2: number) => (
                <path key={key} d={`M${x1} ${y1}C${x1} ${(y1 + y2) / 2} ${x2} ${(y1 + y2) / 2} ${x2} ${y2}`} />
              );
              return (
                <g key={picture.dots[at]!.id}>
                  {row.passing.map(([a, b]) => line(`p${a}`, x(a), top, x(b), bottom))}
                  {row.incoming.map((a) => line(`i${a}`, x(a), top, x(row.column), middle))}
                  {/* The history goes on below, but not in this picture. */}
                  {(at < rows.length - 1 ? row.outgoing : []).map((b) => line(`o${b}`, x(row.column), middle, x(b), bottom))}
                </g>
              );
            })}
          </svg>
          <ol>
            {picture.dots.map((dot, at) => {
              const key = keys.get(dot.id)!;
              const origin = dot.from ?? undefined;
              return (
                <li key={dot.id}>
                  <span
                    className="stage-dot"
                    data-key={`dot ${key}`}
                    data-origin={origin && `dot ${origin}`}
                    data-marked={marked.has(dot.id) || undefined}
                    data-target={dot.id === target || undefined}
                    style={{ marginInlineStart: x(rows[at]!.column) - 6, marginInlineEnd: lanes * LANE - x(rows[at]!.column) - 6 }}
                  />
                  {names
                    .filter((name) => name.commit === dot.id)
                    .map((name) => (
                      <span key={name.kind + name.name} className="stage-name" data-key={`name ${name.kind} ${name.name}`}>
                        <Tag icon={name.current ? Check : ICONS[name.kind]} tone={name.current ? 'current' : name.kind === 'tag' ? 'tag' : 'plain'}>
                          {name.name}
                        </Tag>
                      </span>
                    ))}
                  {!picture.branch && dot.id === picture.head && (
                    <span className="stage-name" data-key="name head">
                      <Tag tone="current">HEAD</Tag>
                    </span>
                  )}
                  <span className="stage-subject" data-key={`text ${key}`} data-origin={origin && `text ${origin}`} title={dot.subject}>
                    {dot.subject}
                  </span>
                </li>
              );
            })}
          </ol>
        </div>
      </div>
    </div>
  );
});

function Files({ title, files, count, goes }: { title: string; files: TouchedFile[]; count: number; goes?: string }) {
  const { t } = useI18n();
  const { names } = useKit();
  const rest = count - Math.min(files.length, MOST_FILES);
  return (
    <div className="stage-files">
      <h4>{title}</h4>
      <ul>
        {files.slice(0, MOST_FILES).map((file) => (
          <li key={file.path} className="stage-file" data-key={`file ${file.path}`} data-goes={goes} title={file.path}>
            <FileText size={14} aria-hidden />
            <span>{file.path.split('/').at(-1)}</span>
            <span className={names.mono}>{file.kind}</span>
          </li>
        ))}
      </ul>
      {!files.length && <p className={names.muted} data-fade>{t('rehearse.no_files')}</p>}
      {rest > 0 && <p className={names.muted}>{t('rehearse.more_files', { count: rest })}</p>}
    </div>
  );
}
