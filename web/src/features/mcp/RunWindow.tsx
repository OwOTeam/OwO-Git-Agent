import { Play } from 'lucide-react';
import type { ToolServer } from '../../api/types';
import { useI18n } from '../../i18n';
import { useServerTest, type ToolServersState } from '../../logic/servers';
import { useKit } from '../../parts/kit';
import { Tools } from './Tools';
import { Exact } from './words';

interface Props {
  server: ToolServer;
  state: ToolServersState;
  /** It was added a moment ago. */
  fresh?: boolean;
  onClose: () => void;
}

/** The first start of a server from the directory. Nothing of it has run before. */
export function RunWindow({ server, state, fresh, onClose }: Props) {
  const { t } = useI18n();
  const { Button, Loading, Problem, Window, names } = useKit();
  const { tools, error, busy, test } = useServerTest(state.list.reload);
  const { reach } = server;
  const program = reach.kind === 'program';
  return (
    <Window
      title={t(fresh ? 'mcp.added_title' : 'mcp.run_title', { name: server.name })}
      stays={busy}
      onClose={onClose}
      footer={
        tools ? (
          <Button kind="primary" onClick={onClose}>
            {t('common.close')}
          </Button>
        ) : (
          <>
            <Button first onClick={onClose}>
              {t(busy ? 'mcp.in_background' : 'mcp.later')}
            </Button>
            <Button kind="primary" icon={Play} busy={busy} onClick={() => void test(async () => server.id)}>
              {t(program ? 'mcp.run' : 'mcp.connect')}
            </Button>
          </>
        )
      }
    >
      <p>{t(program ? 'mcp.run_text' : 'mcp.connect_text')}</p>
      <Exact label={t(program ? 'servers.line' : 'servers.url')} text={program ? reach.line : reach.url} />
      {busy && <Loading label={t(program ? 'mcp.running' : 'mcp.connecting')} />}
      {error && <Problem error={error} />}
      {error && <p className={names.muted}>{t('mcp.stays_off')}</p>}
      {tools && <p>{t('mcp.is_on')}</p>}
      <Tools tools={tools} />
    </Window>
  );
}
