import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useHook } from '../../logic/hook';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';

/** Looks for secrets in commits from the terminal and from agents, too. */
export function HookChoice({ project }: { project: Project }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { hook, busy, change } = useHook(project);
  if (!hook) return null;
  const taken = hook.state === 'taken' || hook.state === 'elsewhere';
  return (
    <div className="secrets__hook">
      <label className={names.check}>
        <Tick
          type="checkbox"
          checked={hook.state === 'on'}
          busy={busy}
          disabled={taken}
          onChange={(event) => void change(event.target.checked)}
        />
        <span>{t('hook.label')}</span>
      </label>
      <p className={names.muted}>{t(taken ? `hook.${hook.state}` : 'hook.hint')}</p>
    </div>
  );
}
