import { Plus } from 'lucide-react';
import { useState } from 'react';
import type { ToolServer } from '../../api/types';
import { useI18n } from '../../i18n';
import { useToolServers } from '../../logic/servers';
import { useKit } from '../../parts/kit';
import { ServerWindow } from './ServerWindow';
import '../usage/usage.css';

/** MCP servers, whose tools the model may use for an answer. */
export function ToolServers() {
  const { t } = useI18n();
  const { Button, Card, Problem, names } = useKit();
  const state = useToolServers();
  const { list } = state;
  const [open, setOpen] = useState<ToolServer | 'new' | null>(null);
  return (
    <Card title={t('servers.title')}>
      <p className={names.muted}>{t('servers.text')}</p>
      {list.error && !list.data && <Problem error={list.error} onRetry={list.reload} />}
      {list.data && list.data.length > 0 && (
        <ul className="usage-list" aria-label={t('servers.title')}>
          {list.data.map((server) => (
            <li key={server.id}>
              <span className="usage-list__text">
                <strong>{server.name}</strong>
                <span className={names.muted}>{server.reach.kind === 'program' ? server.reach.line : server.reach.url}</span>
              </span>
              <input
                type="checkbox"
                role="switch"
                className="switch"
                aria-label={t('servers.use', { name: server.name })}
                checked={server.on}
                disabled={state.busy === 'turn'}
                onChange={(event) => void state.turn(server, event.target.checked)}
              />
              <Button label={t('services.set_up_one', { name: server.name })} onClick={() => setOpen(server)}>
                {t('services.set_up')}
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div className={names.row}>
        <Button icon={Plus} onClick={() => setOpen('new')}>
          {t('servers.add')}
        </Button>
      </div>
      {open && <ServerWindow server={open === 'new' ? null : open} state={state} onClose={() => setOpen(null)} />}
    </Card>
  );
}
