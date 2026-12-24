import { EyeOff } from 'lucide-react';
import type { IgnoreRules, RuleFile } from '../../api/ignore';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { countRules, useForget, useIgnoreRules, useRuleText } from '../../logic/ignore';
import { useKit } from '../../parts/kit';
import { EditActions, Editor, Refused } from '../files/TextPane';
import './ignore.css';

/** Files in the list before somebody asks for more. */
const FIRST = 6;

/** The files that say what Git ignores: to read, to change, and what they do not reach. */
export function Rules({ project }: { project: Project }) {
  const { t } = useI18n();
  const { Loading, Problem, names } = useKit();
  const { rules, files, chosen, choose } = useIgnoreRules(project);
  if (!rules.data) return rules.error ? <Problem error={rules.error} onRetry={rules.reload} /> : <Loading />;
  return (
    <div className="rules">
      {rules.error && <Problem error={rules.error} onRetry={rules.reload} />}
      <p className={names.muted}>{t('ignore.intro')}</p>
      <div className="rules__files">
        <ul className="plain-list plain-list--pick" aria-label={t('ignore.title')}>
          {files.map((file) => (
            <li key={file.place + file.path}>
              <button type="button" aria-current={file === chosen || undefined} onClick={() => choose(file)}>
                <span className="plain-list__text">{file.place === 'project' ? file.path : t(`ignore.${file.place}`)}</span>
                <small className={names.muted}>{t('ignore.rules', { count: countRules(file.text) })}</small>
              </button>
            </li>
          ))}
        </ul>
        <Text key={chosen.place + chosen.path} project={project} file={chosen} />
      </div>
      <WithoutEffect project={project} rules={rules.data} />
    </div>
  );
}

function Text({ project, file }: { project: Project; file: RuleFile }) {
  const { t } = useI18n();
  const { Loading, Problem, names } = useKit();
  const state = useRuleText(project, file);
  const { file: read } = state;
  return (
    <section className="rules__text" aria-label={file.path}>
      <div className="rules__head">
        <p className={names.muted}>
          {t(`ignore.${file.place}_text`)}
          {file.place !== 'project' && <span className={`rules__path ${names.mono}`}>{file.path}</span>}
        </p>
        {file.place !== 'user' && <EditActions {...{ state, project, path: file.path }} rewrite={false} />}
      </div>
      <Refused state={state} />
      {read.error && !read.data && <Problem error={read.error} onRetry={read.reload} />}
      {read.loading && <Loading />}
      {read.data && <Editor state={state} path={file.path} />}
    </section>
  );
}

function WithoutEffect({ project, rules }: { project: Project; rules: IgnoreRules }) {
  const { t } = useI18n();
  const { Button, Card, Disclose, names } = useKit();
  const { busy, forget } = useForget(project);
  const { without_effect: paths, more } = rules;
  if (!paths.length) return null;
  const list = (some: string[]) => (
    <ul className="plain-list">
      {some.map((path) => (
        <li key={path} className="plain-list__row">
          <span className={`plain-list__text ${names.mono}`}>{path}</span>
          <Button icon={EyeOff} label={t('ignore.forget_one', { path })} disabled={busy} onClick={() => void forget([path])}>
            {t('ignore.forget')}
          </Button>
        </li>
      ))}
    </ul>
  );
  const rest = paths.slice(FIRST);
  return (
    <Card title={t('ignore.kept_title')}>
      <p className={names.muted}>{t('ignore.kept_text')}</p>
      {list(paths.slice(0, FIRST))}
      {rest.length > 0 && <Disclose summary={t('ignore.kept_rest', { count: rest.length })}>{list(rest)}</Disclose>}
      {more && <p className={names.muted}>{t('ignore.kept_more')}</p>}
      {paths.length > 1 && !more && (
        <div className={names.row}>
          <Button busy={busy} onClick={() => void forget(paths)}>
            {t('ignore.forget_all')}
          </Button>
        </div>
      )}
    </Card>
  );
}
