import { Play, Square } from 'lucide-react';
import type { ToolServer } from '../../api/types';
import { useI18n } from '../../i18n';
import { useServerTest, type ToolServersState } from '../../logic/servers';
import { useKit } from '../../parts/kit';
import { Tools } from './Tools';
import { shownOf, Whole } from './words';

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
  const { tools, error, busy, test } = useServerTest(state);
  const program = server.reach.kind === 'program';
  // The user did that. It is no problem.
  const stopped = error?.code === 'mcp_stopped';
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
        ) : busy ? (
          <>
            <Button onClick={onClose}>{t('mcp.in_background')}</Button>
            <Button kind="caution" icon={Square} busy={state.busy === 'stop'} onClick={() => void state.stop(server)}>
              {t('mcp.stop')}
            </Button>
          </>
        ) : (
          <>
            <Button first onClick={onClose}>
              {t('mcp.later')}
            </Button>
            <Button kind="primary" icon={Play} onClick={() => void test(async () => server.id)}>
              {t(program ? 'mcp.run' : 'mcp.connect')}
            </Button>
          </>
        )
      }
    >
      {!tools && <p>{t(program ? 'mcp.run_text' : 'mcp.connect_text')}</p>}
      <div className="mcp-part">
        <Whole label={t(program ? 'servers.line' : 'servers.url')} shown={shownOf(server)} />
      </div>
      {busy && <Loading label={t(program ? 'mcp.running' : 'mcp.connecting')} />}
      {error && !stopped && <Problem error={error} />}
      {error && <p className={names.muted}>{t(stopped ? 'mcp.stopped' : 'mcp.stays_off')}</p>}
      {tools && <p>{t('mcp.is_on')}</p>}
      <Tools tools={tools} />
    </Window>
  );
}
