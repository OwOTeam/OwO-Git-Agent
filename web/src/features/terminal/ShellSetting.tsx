import { useI18n } from '../../i18n';
import { useTerminalShells } from '../../logic/terminals';
import { useKit } from '../../parts/kit';

export function ShellSetting() {
  const { t } = useI18n();
  const { Card, Choice, Loading, Problem, names } = useKit();
  const { view, busy, save } = useTerminalShells();
  const data = view.data;
  const label = t('terminal.title');
  const system = data?.system ? t('terminal.system_name', { name: data.system }) : t('terminal.system');
  const preferred = data?.preferred ?? '';
  const gone = preferred !== '' && !data?.available.some((shell) => shell.id === preferred);
  return (
    <Card>
      <Choice label={label}>
        {data && (
          <select
            className={names.input}
            aria-label={label}
            aria-busy={busy || undefined}
            value={preferred}
            onChange={(event) => {
              if (!busy) void save(event.target.value ? Number(event.target.value) : null);
            }}
          >
            <option value="">{system}</option>
            {gone && <option value={preferred} disabled>{t('terminal.shell_unavailable')}</option>}
            {data.available.map((shell) => <option key={shell.id} value={shell.id}>{shell.name}</option>)}
          </select>
        )}
        {view.loading && <Loading />}
      </Choice>
      {view.error && <Problem error={view.error} onRetry={view.reload} />}
    </Card>
  );
}
