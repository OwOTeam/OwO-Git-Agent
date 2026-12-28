import { RefreshCw } from 'lucide-react';
import type { ToolServer } from '../../api/types';
import { useI18n } from '../../i18n';
import { useServerUpdate } from '../../logic/mcpMarket';
import type { ToolServersState } from '../../logic/servers';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { Answers } from './Answers';
import { Facts, Part, Whole, Why, WhyNot } from './words';

/** A newer version, before and after. Nothing changes until the user agrees. */
export function UpdateWindow({ server, state, onClose }: { server: ToolServer; state: ToolServersState; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Loading, Problem, Window, names } = useKit();
  const { notify } = useShell();
  const { update, shown, typed, fill, ready, error, busy, lookAgain, install } = useServerUpdate(server);
  const { data } = update;
  const changed = error?.code === 'mcp_market_changed';
  const go = async () => {
    if (!(await install())) return;
    await state.list.reload();
    notify({ tone: 'ok', title: t('mcp.updated', { name: server.name, version: data!.server.version }) });
    onClose();
  };
  return (
    <Window
      title={t('mcp.update_title', { name: server.name })}
      stays
      onClose={onClose}
      footer={
        <>
          <Button first onClick={onClose}>
            {t('common.cancel')}
          </Button>
          <Button kind="primary" busy={busy} disabled={!ready || changed} onClick={() => void go()}>
            {t('mcp.update')}
          </Button>
        </>
      }
    >
      {update.error && !data && <Problem error={update.error} onRetry={update.reload} />}
      {update.loading && !data && <Loading />}
      {data && (
        <>
          <p>{t('mcp.update_text')}</p>
          <Facts server={data.server} />
          <Part title={t('mcp.now')}>
            <Whole label={t('mcp.now')} shown={data.now} />
          </Part>
          {data.refusal && <WhyNot refusal={data.refusal} />}
          {shown && (
            <Part title={t('mcp.then')}>
              <Whole label={t('mcp.then')} shown={shown} />
              {shown.elsewhere && <Why>{t('mcp.elsewhere', { host: shown.elsewhere })}</Why>}
              <ul className="mcp-points">
                {shown.settings.length > 0 && <li>{t('mcp.asks_more', { count: shown.settings.length })}</li>}
                {server.allowed.length > 0 && <li>{t('mcp.asks_again', { count: server.allowed.length })}</li>}
                <li>{t(server.on ? 'mcp.next_use' : 'mcp.next_run')}</li>
              </ul>
            </Part>
          )}
          {shown && shown.settings.length > 0 && (
            <Part title={t('mcp.needs')}>
              <Answers settings={shown.settings} typed={typed} onFill={fill} />
            </Part>
          )}
        </>
      )}
      {error && <Problem error={error} />}
      {changed && (
        <div className={names.row}>
          <Button icon={RefreshCw} onClick={() => void lookAgain()}>
            {t('common.try_again')}
          </Button>
        </div>
      )}
    </Window>
  );
}
