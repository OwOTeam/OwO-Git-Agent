import { useI18n } from '../../i18n';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { ToolServers } from './ToolServers';
import './mcp.css';

/** In the settings: the MCP servers whose tools “Ask AI” may use. */
export function McpSettings() {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const { openSettings } = useShell();
  return (
    <>
      <ToolServers />
      <div className="mcp-link">
        <p className={names.muted}>{t('servers.other_way')}</p>
        <Button kind="quiet" label={t('servers.open_services')} onClick={() => openSettings('models')}>
          {t('servers.open')}
        </Button>
      </div>
    </>
  );
}
