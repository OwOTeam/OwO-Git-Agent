import { Copy, Ellipsis, GitBranchPlus } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Commit, CommitDetail, Label, Project, Status } from '../../api/types';
import { api } from '../../api/client';
import { useI18n } from '../../i18n';
import { reflow, splitTrailers } from '../../lib/message';
import { useResource } from '../../lib/useResource';
import { useMenu } from '../../logic/menu';
import { useCommitMenu } from '../../logic/menus';
import type { Checked } from '../../logic/signatures';
import { Labels } from '../../parts/Labels';
import { useKit } from '../../parts/kit';
import { SignatureLine } from '../SignatureMark';

interface Props {
  project: Project;
  status: Status;
  detail: CommitDetail;
  subject: string;
  body: string;
  checked: Checked | undefined;
  /** Shows another commit. */
  onSelect: (id: string) => void;
}

/** What a commit is about, and then who, when, where, each in its own place. */
export function CommitFacts({ project, status, detail, subject, body, checked, onSelect }: Props) {
  const { t, dateTime, ago } = useI18n();
  const { Card, IconButton, Button, names } = useKit();
  const menu = useMenu();
  const { entries, git } = useCommitMenu(project, status);
  const commit: Commit = detail;
  const { text, trailers } = splitTrailers(body);
  // A rebase or an edit makes a new version of a commit.
  const redone = detail.committed_at !== detail.date || detail.committer !== detail.author;
  return (
    <>
      <header className="commit-head">
        <h2 data-copyable>{subject}</h2>
        <div className="commit-head__actions">
          <Button
            icon={GitBranchPlus}
            disabled={Boolean(status.operation)}
            onClick={() => void git.branchFrom(commit.id, commit.id.slice(0, 8))}
          >
            {t('git.branch_here')}
          </Button>
          <IconButton
            icon={Ellipsis}
            label={t('git.more')}
            onClick={(event) => menu.open(event, subject, entries(commit))}
          />
        </div>
      </header>
      {(text || trailers.length > 0) && (
        <Card title={t('commit.description')}>
          {text && <p className="commit-text">{reflow(text)}</p>}
          {trailers.length > 0 && (
            <dl className="facts facts--lines">
              {trailers.map(({ name, value }) => (
                <div key={name + value}>
                  <dt>{name}</dt>
                  <dd>{value}</dd>
                </div>
              ))}
            </dl>
          )}
        </Card>
      )}
      <Card title={t('commit.facts')}>
        <dl className="facts facts--lines">
          <Fact name={t('commit.author')}>
            {detail.author} <span className={names.muted}>{detail.email}</span>
          </Fact>
          <Fact name={t('commit.time')}>
            {dateTime(detail.date)} <span className={names.muted}>{ago(detail.date)}</span>
          </Fact>
          {redone && (
            <Fact name={t('commit.committer')}>
              {detail.committer} <span className={names.muted}>{dateTime(detail.committed_at)}</span>
            </Fact>
          )}
          {checked && (
            <Fact name={t('commit.signature')}>
              <SignatureLine checked={checked} />
            </Fact>
          )}
          <Fact name={t('commit.places')}>
            {detail.labels.length > 0 ? (
              <Labels labels={detail.labels} />
            ) : (
              <span className={names.muted}>{t('commit.no_places')}</span>
            )}
            <Around project={project} commit={commit.id} here={detail.labels} />
          </Fact>
          <Fact name={t('commit.id')}>
            <span className="commit-id">
              <span className={names.mono}>{commit.id}</span>
              <IconButton icon={Copy} label={t('git.copy_id')} onClick={() => void git.copy(commit.id)} />
            </span>
          </Fact>
          {commit.parents.length > 0 && (
            <Fact name={t(commit.parents.length > 1 ? 'commit.parents' : 'commit.parent')}>
              <span className={names.row}>
                {commit.parents.map((parent) => (
                  <button key={parent} type="button" className="commit-link" onClick={() => onSelect(parent)}>
                    {parent.slice(0, 8)}
                  </button>
                ))}
              </span>
            </Fact>
          )}
        </dl>
      </Card>
    </>
  );
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div>
      <dt>{name}</dt>
      <dd>{children}</dd>
    </div>
  );
}

/** Branches that have the commit further back. Only looked for on request. */
function Around({ project, commit, here }: { project: Project; commit: string; here: Label[] }) {
  const { t } = useI18n();
  const { Disclose } = useKit();
  return (
    <Disclose summary={t('commit.contained')}>
      <Containing project={project} commit={commit} here={here} />
    </Disclose>
  );
}

function Containing({ project, commit, here }: { project: Project; commit: string; here: Label[] }) {
  const { t } = useI18n();
  const { Loading, Problem, names } = useKit();
  const found = useResource(`${project.id}:${commit}`, () =>
    api.get<Label[]>(`/projects/${project.id}/commits/${commit}/branches`),
  );
  if (found.error) return <Problem error={found.error} />;
  if (!found.data) return <Loading />;
  const others = found.data.filter((label) => !here.some((own) => own.kind === label.kind && own.name === label.name));
  if (!others.length) return <p className={names.muted}>{t('commit.contained_none')}</p>;
  return <Labels labels={others} />;
}
