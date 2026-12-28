import { useState } from 'react';
import { useI18n } from '../../i18n';
import { useMcpMarket } from '../../logic/mcpMarket';
import { useToolServers } from '../../logic/servers';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { SettingsTarget } from '../guide/SettingsTarget';
import { Market } from './Market';
import { OwnServer } from './OwnServer';
import { ToolServers } from './ToolServers';
import './mcp.css';

/** In the settings: the MCP servers whose tools “Ask AI” may use, and where to find more. */
export function McpSettings() {
  const { t } = useI18n();
  const { Button, Card, Problem, Views, names } = useKit();
  const { openSettings } = useShell();
  const servers = useToolServers();
  const market = useMcpMarket();
  const [view, setView] = useState('added');
  const { host, state } = market;
  return (
    <>
      <OwnServer />
      <h2 className="mcp-heading">{t('mcp.external_title')}</h2>
      <Card>
        {host && (
          <Views
            label={t('mcp.view')}
            value={view}
            options={[
              { id: 'added', label: t('mcp.view_added', { count: servers.list.data?.length ?? 0 }) },
              { id: 'market', label: t('mcp.view_market') },
            ]}
            onChange={setView}
          />
        )}
        <p className={names.muted}>{t('servers.text')}</p>
        {state.error && !state.data && <Problem error={state.error} onRetry={state.reload} />}
      </Card>
      {host && view === 'market' ? (
        <Market market={market} servers={servers} onLeave={() => setView('added')} />
      ) : (
        <>
          <SettingsTarget label={t('servers.title')} from={(opener) => Boolean(opener?.closest('[data-to-mcp]'))}>
            <ToolServers state={servers} market={market} />
          </SettingsTarget>
          <div className="mcp-link" data-from-mcp>
            <p className={names.muted}>{t('servers.other_way')}</p>
            <Button kind="quiet" label={t('servers.open_services')} onClick={() => openSettings('models')}>
              {t('servers.open')}
            </Button>
          </div>
        </>
      )}
    </>
  );
}
