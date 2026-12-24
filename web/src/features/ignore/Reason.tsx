import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useIgnoreReason } from '../../logic/ignore';
import { useTools } from '../../logic/tools';
import { useKit } from '../../parts/kit';

/** Which rule leaves out a path. Nothing if it is not ignored, unless `asked`. */
export function Reason({ project, path, asked }: { project: Project; path: string; asked?: boolean }) {
  const { t } = useI18n();
  const { Button, Loading, Problem } = useKit();
  const tools = useTools();
  const { data, error, loading, reload } = useIgnoreReason(project, path);
  if (!asked && !data?.reason) return null;
  if (loading) return <Loading />;
  if (!data) return error ? <Problem error={error} onRetry={reload} /> : null;
  const { reason } = data;
  return (
    <div className="reason">
      <p>
        {reason
          ? t('ignore.reason', { rule: reason.rule, source: reason.source, line: reason.line })
          : t(path.endsWith('/') ? 'ignore.reason_folder' : 'ignore.reason_none')}
      </p>
      <Button onClick={() => tools.open({ kind: 'ignore', project })}>{t('ignore.show')}</Button>
    </div>
  );
}
