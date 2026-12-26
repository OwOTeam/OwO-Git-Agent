import { Plus, RefreshCw } from 'lucide-react';
import type { McpShown, McpWay } from '../../api/mcp';
import type { ToolServer } from '../../api/types';
import { useI18n } from '../../i18n';
import { lacks, RUNNER_PAGES } from '../../lib/mcp';
import { useAddition } from '../../logic/mcpMarket';
import { useKit } from '../../parts/kit';
import { Answers } from './Answers';
import { About, Facts, Lacking, Part, Whole, WhyNot } from './words';

interface Props {
  /** In the directory, and what it is called on the page. */
  name: string;
  title: string;
  onAdded: (server: ToolServer) => void;
  onClose: () => void;
}

/** Everything that would run or be contacted is shown before it is added. */
export function AddWindow({ name, title, onAdded, onClose }: Props) {
  const { t } = useI18n();
  const { Button, Loading, Problem, Views, Window, names } = useKit();
  const { detail, way, setKind, typed, fill, shown, ready, error, busy, lookAgain, add } = useAddition(name);
  const { server, missing } = detail.data ?? {};
  const lacking = way && missing && lacks(way, missing);
  const changed = error?.code === 'mcp_market_changed';
  return (
    <Window
      title={t('mcp.add_title', { name: title })}
      stays
      onClose={onClose}
      footer={
        <>
          <p className={`${names.muted} mcp-aside`}>{way && t(`mcp.not_yet_${way.kind}`)}</p>
          <Button first onClick={onClose}>
            {t('common.cancel')}
          </Button>
          <Button
            kind="primary"
            icon={Plus}
            busy={busy}
            disabled={!ready || Boolean(lacking) || changed}
            onClick={() => void add().then((added) => added && onAdded(added))}
          >
            {t('mcp.add')}
          </Button>
        </>
      }
    >
      {detail.error && !server && <Problem error={detail.error} onRetry={detail.reload} />}
      {detail.loading && !server && <Loading />}
      {server && (
        <>
          <About text={server.about} />
          <Facts server={server} />
          {server.refusal && <WhyNot refusal={server.refusal} />}
          {server.ways.length > 1 && (
            <Views
              label={t('mcp.where')}
              value={way!.kind}
              options={server.ways.map(({ kind }) => ({ id: kind, label: t(`mcp.at_${kind}`) }))}
              onChange={(kind) => setKind(kind as McpWay['kind'])}
            />
          )}
          {way && <WhatHappens way={way} shown={shown} />}
          {lacking && <Lacking runner={lacking} />}
          {way && way.settings.length > 0 && (
            <Part title={t('mcp.needs')}>
              <Answers settings={way.settings} typed={typed} onFill={fill} />
            </Part>
          )}
          {way && (
            <Part title={t('mcp.gets')}>
              <ul className="mcp-points">
                {way.settings.length > 0 && <li>{t('mcp.gets_answers')}</li>}
                <li>{t('mcp.gets_questions')}</li>
              </ul>
            </Part>
          )}
        </>
      )}
      {error && <Problem error={error} />}
      {changed && (
        <div className={names.row}>
          <Button icon={RefreshCw} onClick={() => void lookAgain()}>
            {t('mcp.look_again')}
          </Button>
        </div>
      )}
    </Window>
  );
}

function WhatHappens({ way, shown }: { way: McpWay; shown: McpShown | undefined }) {
  const { t } = useI18n();
  const { Loading, Note, names } = useKit();
  const program = way.kind === 'program';
  const title = t(program ? 'mcp.will_run' : 'mcp.will_connect');
  const silent = !program && !way.settings.some((setting) => setting.secret);
  return (
    <>
      <Part title={title}>
        {shown ? <Whole label={title} shown={shown} /> : <Loading />}
        {program && (
          <p className={names.muted}>
            {t('mcp.downloads', { runner: RUNNER_PAGES[way.runner].name, host: way.host })}
            {way.moving && ` ${t('mcp.moving')}`}
          </p>
        )}
        {silent && <p className={names.muted}>{t('mcp.sign_in_text')}</p>}
      </Part>
      <Note>{t(program ? 'mcp.risk_program' : 'mcp.risk_address')}</Note>
    </>
  );
}
