import { EyeOff } from 'lucide-react';
import { useMemo } from 'react';
import type { IgnoreRules, RuleFile } from '../../api/ignore';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { filesIn } from '../../lib/tree';
import { countRules, useForget, useIgnoreRules, useRuleText } from '../../logic/ignore';
import { useKit } from '../../parts/kit';
import { PathList } from '../files/PathList';
import { EditActions, Editor, Refused } from '../files/TextPane';
import './ignore.css';

/** The files that say what Git ignores: to read, to change, and what they do not reach. */
export function Rules({ project }: { project: Project }) {
  const { t } = useI18n();
  const { Loading, Problem, names } = useKit();
  const { rules, projectFiles, fixed, chosen, choose } = useIgnoreRules(project);
  if (!rules.data) return rules.error ? <Problem error={rules.error} onRetry={rules.reload} /> : <Loading />;
  const count = (file: RuleFile) => <small className={`rules__count ${names.muted}`}>{t('ignore.rules', { count: countRules(file.text) })}</small>;
  return (
    <div className="rules">
      {rules.error && <Problem error={rules.error} onRetry={rules.reload} />}
      <p className={names.muted}>{t('ignore.intro')}</p>
      <div className="rules__files">
        <div className="rules__pick">
          <ul className="plain-list plain-list--pick" aria-label={t('ignore.fixed_files')}>
            {fixed.map((file) => (
              <li key={file.place + file.path}>
                <button type="button" aria-current={file === chosen || undefined} onClick={() => choose(file)}>
                  <span className="plain-list__text">{t(`ignore.${file.place}`)}</span>
                  {count(file)}
                </button>
              </li>
            ))}
          </ul>
          <PathList
            title={t('ignore.project_files')}
            label={t('ignore.project_files')}
            files={projectFiles}
            note={count}
            selected={chosen.place === 'project' ? chosen.path : null}
            onSelect={choose}
            countLabel="files.paths_inside"
          />
        </div>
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
  const { Button, names } = useKit();
  const { busy, forget } = useForget(project);
  const { without_effect: paths, more } = rules;
  const files = useMemo(() => [...new Set(paths)].map((path) => ({ path })), [paths]);
  return (
    <PathList
      title={t('ignore.kept_title')}
      label={t('ignore.kept_title')}
      files={files}
      selected={null}
      card
      hideEmpty
      countLabel="files.paths_inside"
      actions={({ path }, tabIndex) => (
        <Button tabIndex={tabIndex} icon={EyeOff} label={t('ignore.forget_one', { path })} busy={busy} onClick={() => void forget([path])}>
          {t('ignore.forget')}
        </Button>
      )}
      folderActions={({ path, tabIndex, count, files, searching }) => (
        <Button
          tabIndex={tabIndex}
          icon={EyeOff}
          label={searching ? `${t('ignore.forget_matches', { count })} · ${path}` : t('ignore.forget_folder', { path })}
          busy={busy}
          onClick={() => void forget(filesIn(path, files).map((file) => file.path))}
        >
          {t('ignore.forget')}
        </Button>
      )}
      after={(matches, searching) => (
        <>
          <p className={names.muted}>{t('ignore.kept_hint')}</p>
          {more && <p className={names.muted}>{t('ignore.kept_limit')}</p>}
          {(searching ? matches.length > 0 : matches.length > 1 && !more) && (
            <div className={names.row}>
              <Button busy={busy} onClick={() => void forget(matches.map((file) => file.path))}>
                {searching ? t('ignore.forget_matches', { count: matches.length }) : t('ignore.forget_all')}
              </Button>
            </div>
          )}
        </>
      )}
    />
  );
}
