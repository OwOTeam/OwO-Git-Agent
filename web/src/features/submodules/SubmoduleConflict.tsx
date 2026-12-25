import type { ReactNode } from 'react';
import type { SubmoduleSides, Walk } from '../../api/submodules';
import type { Commit, Project, Side } from '../../api/types';
import { useI18n } from '../../i18n';
import { sideTitle, type useResolver } from '../../logic/conflicts';
import { useSubmoduleConflict } from '../../logic/submoduleConflict';
import { shortened } from '../../logic/submodules';
import { useKit } from '../../parts/kit';
import { CommitList, count, OpenButton } from './StepView';
import './submodules.css';

interface Props {
  project: Project;
  path: string;
  sides: SubmoduleSides;
  ours: Side;
  theirs: Side;
  resolver: ReturnType<typeof useResolver>;
}

/** Both sides want the submodule at another commit. There are no lines to choose from, only the commits. */
export function SubmoduleConflict({ project, path, sides, ours, theirs, resolver }: Props) {
  const { t } = useI18n();
  const { Loading, names } = useKit();
  const { between, comparing, third, complete } = useSubmoduleConflict(project, path, sides, resolver.file.reload);
  const is = between?.standing.is;
  const own = between ? count(between) : { more: 0, gone: 0 };
  const choose = (whole: 'ours' | 'theirs' | 'as_is', commit: string | null, label: string) => {
    const about = commit
      ? { text: t('submodules.choose_text', { commit: shortened(commit) }), confirm: t('submodules.choose') }
      : { text: t('submodules.choose_gone_text'), confirm: t('submodules.choose_gone') };
    void resolver.resolveWhole(whole, label, about);
  };
  const side = (whole: 'ours' | 'theirs', commits: Commit[], all: number, best: boolean) => {
    const commit = sides[whole];
    const letter = whole === 'ours' ? 'a' : 'b';
    const title = `${letter.toUpperCase()} · ${sideTitle(whole === 'ours' ? ours : theirs, t)}`;
    const label = commit ? t(`conflict.use_${letter}`) : t('submodules.choose_gone_like', { side: letter.toUpperCase() });
    return (
      <Choice
        title={title}
        commit={commit}
        button={label}
        best={best}
        busy={resolver.busy === whole}
        onChoose={() => choose(whole, commit, commit ? `${label} (${shortened(commit)})` : label)}
      >
        {commits.length > 0 && (
          <>
            <p>{t('submodules.only_here', { count: all })}</p>
            <CommitList commits={commits} all={all} />
          </>
        )}
      </Choice>
    );
  };
  return (
    <div className="submodules-update">
      <p>{t(sides.ours && sides.theirs ? 'submodules.conflict_text' : 'submodules.conflict_gone')}</p>
      {comparing && <Loading />}
      {between && <Compared is={is} />}
      <div className="submodule-sides">
        {side('ours', between?.gone ?? [], own.gone, !third && is === 'older')}
        {side('theirs', between?.more ?? [], own.more, !third && is === 'newer')}
      </div>
      {third && (
        <Choice
          title={t('submodules.third')}
          commit={third}
          button={t('submodules.use_open')}
          best={complete}
          busy={resolver.busy === 'as_is'}
          onChoose={() => choose('as_is', third, `${t('submodules.use_open')} (${shortened(third)})`)}
        >
          <p className={complete ? undefined : names.muted}>{t(complete ? 'submodules.third_complete' : 'submodules.third_partial')}</p>
        </Choice>
      )}
      {is === 'apart' && !complete && <Both project={project} path={path} />}
    </div>
  );
}

function Compared({ is }: { is: Walk['standing']['is'] | undefined }) {
  const { t } = useI18n();
  const { Note } = useKit();
  if (is === 'unknown') return <Note>{t('submodules.conflict_unknown')}</Note>;
  if (is === 'newer' || is === 'older') return <p>{t('submodules.conflict_contains', is === 'newer' ? { one: 'B', other: 'A' } : { one: 'A', other: 'B' })}</p>;
  return is === 'apart' ? <p>{t('submodules.conflict_apart')}</p> : null;
}

/** Git merges files, but not submodules. */
function Both({ project, path }: { project: Project; path: string }) {
  const { t } = useI18n();
  const { Note } = useKit();
  return (
    <Note>
      <p>{t('submodules.want_both')}</p>
      <OpenButton project={project} path={path} />
    </Note>
  );
}

interface ChoiceProps {
  title: string;
  commit: string | null;
  button: string;
  /** Everything of the other side is in it, too. */
  best: boolean;
  busy: boolean;
  onChoose: () => void;
  children?: ReactNode;
}

function Choice({ title, commit, button, best, busy, onChoose, children }: ChoiceProps) {
  const { t } = useI18n();
  const { Button, Card, names } = useKit();
  return (
    <Card title={title}>
      <p className={names.muted} data-copyable>
        {commit ? t('submodules.at', { commit: shortened(commit) }) : t('submodules.not_there')}
      </p>
      {children}
      <div className={names.row}>
        <Button kind={best ? 'primary' : undefined} busy={busy} onClick={onChoose}>
          {button}
        </Button>
      </div>
    </Card>
  );
}
