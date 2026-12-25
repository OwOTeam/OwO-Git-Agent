import { useI18n } from '../../i18n';
import type { Later } from '../../lib/ruleWords';
import { useKit } from '../../parts/kit';

/** Below a merge that is about to happen: what the push after it will meet, whichever way is taken. */
export function LaterPush({ later }: { later: Later }) {
  const { t } = useI18n();
  const { Note, names } = useKit();
  const { both, merge, rebase, unknown } = later;
  const stops = both.length + merge.length + rebase.length > 0;
  return (
    <>
      {both.map((line) => (
        <Note key={line}>{line}</Note>
      ))}
      {stops && <p className={names.muted}>{t('rule_ahead.later_local')}</p>}
      {unknown && <p className={names.muted}>{unknown}</p>}
    </>
  );
}
