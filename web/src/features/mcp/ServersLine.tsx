import { ArrowRight } from 'lucide-react';
import { useI18n } from '../../i18n';
import { useToolServers } from '../../logic/servers';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import '../usage/usage.css';

/** Among the AI services: where the MCP servers have gone. */
export function ServersLine() {
  const { t } = useI18n();
  const { Button, Card, Problem } = useKit();
  const { openSettings } = useShell();
  const { list } = useToolServers();
  const count = list.data?.length ?? 0;
  const on = list.data?.filter((server) => server.on).length ?? 0;
  return (
    <Card title={t('servers.title')}>
      {list.error && !list.data && <Problem error={list.error} onRetry={list.reload} />}
      <ul className="usage-list">
        <li data-to-mcp>
          <span className="usage-list__text">
            <span>{list.data && t(count ? 'servers.moved' : 'servers.moved_none', { count, on })}</span>
          </span>
          <Button icon={ArrowRight} label={t('servers.open_page')} onClick={() => openSettings('mcp')}>
            {t('servers.open')}
          </Button>
        </li>
      </ul>
    </Card>
  );
}
