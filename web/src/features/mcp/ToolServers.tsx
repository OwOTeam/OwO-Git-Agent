import { Play, Plus, RefreshCw, Settings2, Square } from 'lucide-react';
import { useState } from 'react';
import type { ToolServer } from '../../api/types';
import { useI18n } from '../../i18n';
import { useNewVersions, type McpMarketState } from '../../logic/mcpMarket';
import type { ToolServersState } from '../../logic/servers';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';
import { Command } from '../code';
import { MarketServerWindow } from './MarketServerWindow';
import { RunWindow } from './RunWindow';
import { ServerWindow } from './ServerWindow';
import { UpdateWindow } from './UpdateWindow';
import '../usage/usage.css';

type Open = { what: 'new' } | { what: 'settings' | 'run' | 'update'; server: ToolServer };

/** MCP servers, whose tools the model may use for an answer. */
export function ToolServers({ state, market }: { state: ToolServersState; market: McpMarketState }) {
  const { t } = useI18n();
  const { Button, Card, IconButton, Problem, names } = useKit();
  const { list } = state;
  const [open, setOpen] = useState<Open | null>(null);
  const versions = useNewVersions(state);
  const close = () => setOpen(null);
  const fromMarket = list.data?.some((server) => server.origin);
  return (
    <>
      <Card title={t('servers.title')}>
        {list.error && !list.data && <Problem error={list.error} onRetry={list.reload} />}
        {list.data && list.data.length > 0 && (
          <Gliding className="usage-list" aria-label={t('servers.title')}>
            {list.data.map((server) => (
              <Row key={server.id} server={server} state={state} onOpen={(what) => setOpen({ what, server })} />
            ))}
          </Gliding>
        )}
        <div className={list.data?.length === 0 ? 'mcp-empty' : names.row}>
          {list.data?.length === 0 && <p className={names.muted}>{t('mcp.empty')}</p>}
          <Button icon={Plus} onClick={() => setOpen({ what: 'new' })}>
            {t('servers.add')}
          </Button>
          {fromMarket && market.host && (
            <IconButton icon={RefreshCw} label={t('mcp.check')} busy={versions.busy} disabled={!market.agreed} onClick={() => void versions.check()} />
          )}
        </div>
        {fromMarket && market.host && <p className={names.muted}>{t(market.agreed ? 'mcp.check_text' : 'mcp.check_off')}</p>}
      </Card>
      {/* Not inside the card: its headings are small and pale in the classic interface. */}
      {open?.what === 'new' && <ServerWindow server={null} state={state} onClose={close} />}
      {open?.what === 'settings' &&
        (open.server.origin ? (
          <MarketServerWindow server={open.server} state={state} onClose={close} />
        ) : (
          <ServerWindow server={open.server} state={state} onClose={close} />
        ))}
      {open?.what === 'run' && <RunWindow server={open.server} state={state} onClose={close} />}
      {open?.what === 'update' && <UpdateWindow server={open.server} state={state} onClose={close} />}
    </>
  );
}

function Row({ server, state, onOpen }: { server: ToolServer; state: ToolServersState; onOpen: (what: 'settings' | 'run' | 'update') => void }) {
  const { t } = useI18n();
  const { Button, IconButton, Tag, names } = useKit();
  const { name, reach, on, origin } = server;
  const { news } = origin ?? {};
  const program = reach.kind === 'program';
  // Switched on by the first run, once the user has seen the tools.
  const fresh = origin !== null && !origin.ran && !on;
  const starting = state.isStarting(server);
  return (
    <li className="mcp-mine">
      <span className="usage-list__text">
        <span className="usage-list__name">
          <strong>{name}</strong>
          {news?.kind === 'newer' && <Tag tone="decide">{t('mcp.newer', { version: news.version })}</Tag>}
          {(news?.kind === 'withdrawn' || news?.kind === 'gone') && <Tag tone="warning">{t(`mcp.${news.kind}`)}</Tag>}
          {news?.kind === 'unknown' && <Tag tone="over">{t('mcp.unknown_news')}</Tag>}
          {fresh && <Tag tone="over">{t(starting ? 'mcp.runs_first' : 'mcp.never_ran')}</Tag>}
        </span>
        <span className={names.muted}>{program ? <Command text={reach.line} /> : reach.url}</span>
        <span className={names.muted}>{origin ? t('mcp.from_market', { version: origin.version }) : t('mcp.from_hand')}</span>
        {server.secret_unread && <span className={names.muted}>{t('error.key_unreadable')}</span>}
      </span>
      <span className="mcp-end">
        {server.secret_unread && <IconButton icon={RefreshCw} label={t('common.try_again')} onClick={() => void state.list.reload()} />}
        {news?.kind === 'newer' && (
          <Button kind="quiet" label={t('mcp.see_update_one', { name })} onClick={() => onOpen('update')}>
            {t('mcp.see_update')}
          </Button>
        )}
        <Button icon={Settings2} label={t('services.set_up_one', { name })} onClick={() => onOpen('settings')}>
          {t('services.set_up')}
        </Button>
        {fresh && starting ? (
          <Button
            kind="caution"
            icon={Square}
            label={t('mcp.stop_one', { name })}
            busy={state.busy === 'stop'}
            onClick={() => void state.stop(server)}
          >
            {t('mcp.stop')}
          </Button>
        ) : fresh ? (
          <Button icon={Play} label={t(program ? 'mcp.run_one' : 'mcp.connect_one', { name })} onClick={() => onOpen('run')}>
            {t(program ? 'mcp.run' : 'mcp.connect')}
          </Button>
        ) : (
          <Tick
            type="checkbox"
            role="switch"
            className="switch"
            aria-label={t('servers.use', { name })}
            checked={on}
            busy={state.busy === 'turn'}
            onChange={(event) => void state.turn(server, event.target.checked)}
          />
        )}
      </span>
    </li>
  );
}
