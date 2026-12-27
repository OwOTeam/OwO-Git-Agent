import { Copy } from 'lucide-react';
import { useI18n } from '../../i18n';
import { useCopy } from '../../logic/copy';
import { useKit } from '../../parts/kit';
import { ToolsList } from '../pack/PackTools';
import { TOOLS } from './ownTools';

const COMMAND = 'owo-git-agent mcp';

/** In Settings → MCP: this program's own MCP server for the user's agents. */
export function OwnServer() {
  const { t } = useI18n();
  const copy = useCopy();
  const { Button, Card, Disclose, Tag, names } = useKit();
  const summary = t('mcp.own_tools', { count: TOOLS.length });
  return (
    <Card title={t('mcp.own_title')}>
      <p className={names.muted}>{t('mcp.own_text')}</p>
      <ToolsList policy={undefined} />
      <Disclose summary={summary}>
        <ul className="mcp-tools" aria-label={summary}>
          {TOOLS.map(({ id, label, about, asks }) => (
            <li key={id} className="mcp-tool">
              <span className="mcp-tool__head">
                <strong>{t(label)}</strong>
                <code className={names.mono}>{id}</code>
                <Tag tone={asks ? 'decide' : 'plain'}>{t(asks ? 'mcp.tool_ask' : 'mcp.tool_read')}</Tag>
              </span>
              <span className={names.muted}>{t(about)}</span>
            </li>
          ))}
        </ul>
      </Disclose>
      <div className="mcp-copy">
        <span className={names.muted}>{t('mcp.own_other')}</span>
        <span className="mcp-copy__row">
          <code className={names.mono} data-copyable>
            {COMMAND}
          </code>
          <Button icon={Copy} onClick={() => void copy(COMMAND, t('plan.copied'))}>
            {t('plan.copy')}
          </Button>
        </span>
      </div>
    </Card>
  );
}
