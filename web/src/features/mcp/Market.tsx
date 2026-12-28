import { Check, Plus, Search as SearchIcon } from 'lucide-react';
import { useState } from 'react';
import type { McpMarketServer, Runner } from '../../api/mcp';
import type { ToolServer } from '../../api/types';
import { useI18n } from '../../i18n';
import { isAt, lacks, usable, type Place } from '../../lib/mcp';
import type { McpMarketState } from '../../logic/mcpMarket';
import type { ToolServersState } from '../../logic/servers';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';
import { OutLink } from '../../parts/OutLink';
import { AddWindow } from './AddWindow';
import { RunWindow } from './RunWindow';
import { ServerWindow } from './ServerWindow';
import { About, Lacking, usePublisher, WayTags, WhyNot } from './words';

interface Props {
  market: McpMarketState;
  servers: ToolServersState;
  /** Back to the servers that are there. */
  onLeave: () => void;
}

/** Finds servers in the directory. Before the user agrees, nobody is asked. */
export function Market({ market, servers, onLeave }: Props) {
  const { t } = useI18n();
  const { Choice } = useKit();
  // The button that was pressed is gone then, and the field takes over.
  const [opened, setOpened] = useState(false);
  if (!market.agreed) return <Asking market={market} onYes={() => setOpened(true)} onLeave={onLeave} />;
  return (
    <>
      <Search market={market} first={opened} />
      <Results market={market} servers={servers} />
      <Choice label={t('mcp.market_access')}>
        <Tick
          type="checkbox"
          role="switch"
          className="switch"
          aria-label={t('mcp.market_access')}
          busy={market.busy === 'agree'}
          checked={market.agreed}
          onChange={() => void market.agree(false)}
        />
      </Choice>
    </>
  );
}

/** Said once, before the first request: who is asked, and what they learn. */
function Asking({ market, onYes, onLeave }: Omit<Props, 'servers'> & { onYes: () => void }) {
  const { t } = useI18n();
  const { Button, Card, names } = useKit();
  return (
    <Card title={t('mcp.ask_title')}>
      <ul className="mcp-points">
        <li>{t('mcp.ask_who', { host: market.host! })}</li>
        <li>{t('mcp.ask_what')}</li>
        <li>{t('mcp.ask_address')}</li>
      </ul>
      <div className={names.row}>
        <Button
          kind="primary"
          busy={market.busy === 'agree'}
          onClick={() => {
            onYes();
            void market.agree(true);
          }}
        >
          {t('mcp.ask_yes')}
        </Button>
        <Button onClick={onLeave}>{t('mcp.ask_no')}</Button>
      </div>
      <p className={names.muted}>{t('mcp.ask_later')}</p>
    </Card>
  );
}

function Search({ market, first }: { market: McpMarketState; first: boolean }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { data } = market.found;
  const translated = market.asks && data?.translated;
  return (
    <form
      className="mcp-search"
      role="search"
      onSubmit={(event) => {
        event.preventDefault();
        market.search();
      }}
    >
      <input
        className={names.input}
        type="search"
        autoFocus={first}
        value={market.typed}
        maxLength={100}
        placeholder={t('mcp.search')}
        aria-label={t('mcp.search')}
        onChange={(event) => market.setTyped(event.target.value)}
      />
      <p className={names.muted}>
        {translated && <>{t('mcp.translated', { words: data!.asked })} </>}
        {t('mcp.sent')}
      </p>
      {/* Is there before the results are, or else screen readers say nothing. */}
      <p className="visually-hidden sr" role="status">
        {market.asks && data?.asked && t('mcp.found_count', { count: data.servers.length })}
      </p>
    </form>
  );
}

function Results({ market, servers }: { market: McpMarketState; servers: ToolServersState }) {
  const { t } = useI18n();
  const { Button, Card, Empty, Loading, Problem, Views, names } = useKit();
  const [adding, setAdding] = useState<McpMarketServer | null>(null);
  const [added, setAdded] = useState<ToolServer | null>(null);
  const [byHand, setByHand] = useState(false);
  const { found, asks, place } = market;
  if (!asks) return market.tooShort ? <p className={names.muted}>{t('mcp.too_short')}</p> : null;
  if (found.error) {
    return (
      <>
        <Card title={t('mcp.gone_title')}>
          <Problem error={found.error} onRetry={found.reload} />
          <p>{t('mcp.gone_text')}</p>
          <div className={names.row}>
            <Button icon={Plus} onClick={() => setByHand(true)}>
              {t('servers.add')}
            </Button>
          </div>
        </Card>
        {byHand && <ServerWindow server={null} state={servers} onClose={() => setByHand(false)} />}
      </>
    );
  }
  if (!found.data) return <Loading label={t('mcp.searching')} />;
  const { asked, servers: all, skipped, missing } = found.data;
  if (!asked) return <p className={names.muted}>{t('mcp.too_short')}</p>;
  const has = (server: McpMarketServer) => servers.list.data?.some((own) => own.origin?.name === server.name) ?? false;
  const shown = all.filter((server) => isAt(server, place));
  const label = (id: Place) => t(`mcp.place_${id}`, { count: all.filter((server) => isAt(server, id)).length });
  return (
    <>
      {all.length > 0 && (
        <div className="mcp-filter">
          <Views
            label={t('mcp.where')}
            value={place}
            options={(['all', 'program', 'address'] as Place[]).map((id) => ({ id, label: label(id) }))}
            onChange={(id) => market.setPlace(id as Place)}
          />
        </div>
      )}
      {shown.length === 0 && (
        <Empty icon={SearchIcon} title={t(all.length ? 'mcp.none_there' : 'mcp.no_match', { words: asked })}>
          <Button kind="quiet" onClick={() => all.length ? market.setPlace('all') : market.setTyped('')}>
            {t(all.length ? 'skills.clear_filter' : 'common.clear_search')}
          </Button>
        </Empty>
      )}
      {shown.length > 0 && (
        <ul className="skills" aria-label={t('mcp.found')}>
          {shown.map((server) => (
            <li key={server.name}>
              <Card>
                <Found server={server} missing={missing} has={has(server)} onAdd={() => setAdding(server)} />
              </Card>
            </li>
          ))}
        </ul>
      )}
      {skipped > 0 && <p className={names.muted}>{t('mcp.skipped', { count: skipped })}</p>}
      {adding && (
        <AddWindow
          name={adding.name}
          title={adding.title}
          onAdded={(server) => {
            setAdding(null);
            setAdded(server);
            void servers.list.reload();
          }}
          onClose={() => setAdding(null)}
        />
      )}
      {added && <RunWindow fresh server={added} state={servers} onClose={() => setAdded(null)} />}
    </>
  );
}

function Found({ server, missing, has, onAdd }: { server: McpMarketServer; missing: Runner[]; has: boolean; onAdd: () => void }) {
  const { t, ago, compact } = useI18n();
  const { Button, Tag, names } = useKit();
  const publisher = usePublisher();
  const { title, about, ways, refusal, source, updated, stars, licence } = server;
  const works = usable(server, missing);
  const lacking = works.length === 0 && ways[0] ? lacks(ways[0], missing) : null;
  const facts = [
    publisher(server),
    updated && t('mcp.updated_ago', { time: ago(updated) }),
    stars === null ? t('mcp.stars_unknown') : t('mcp.stars', { count: stars, number: compact(stars) }),
    licence,
  ];
  return (
    <>
      <div className="mcp-row">
        <h3>{title}</h3>
        {has ? (
          <Tag tone="good" icon={Check}>
            {t('mcp.has')}
          </Tag>
        ) : works.length > 0 ? (
          <Button icon={Plus} label={t('mcp.add_title', { name: title })} onClick={onAdd}>
            {t('mcp.add')}
          </Button>
        ) : (
          source && <OutLink href={source}>{t('mcp.fact_source')}</OutLink>
        )}
      </div>
      <About text={about} />
      {ways.length > 0 && <WayTags ways={works.length > 0 ? works : ways} />}
      {refusal && <WhyNot refusal={refusal} />}
      {lacking && <Lacking runner={lacking} />}
      <p className={names.muted}>{facts.filter(Boolean).join(' · ')}</p>
    </>
  );
}
