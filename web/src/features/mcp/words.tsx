import { Globe, Info, KeyRound, Monitor } from 'lucide-react';
import type { ReactNode } from 'react';
import type { McpMarketServer, McpRefusal, McpShown, McpWay, Runner } from '../../api/mcp';
import type { ToolServer } from '../../api/types';
import { useI18n } from '../../i18n';
import { keysOf, RUNNER_PAGES, shortAddress } from '../../lib/mcp';
import { useKit } from '../../parts/kit';
import { OutLink } from '../../parts/OutLink';
import { Command } from '../code';

/** What an entry says about itself. The directory is in English. */
export function About({ text }: { text: string }) {
  const { t } = useI18n();
  return (
    <p className="skill-text" lang={text ? 'en' : undefined}>
      {text || t('mcp.no_about')}
    </p>
  );
}

/** Who published it, as far as the directory has verified it. */
export function usePublisher() {
  const { t } = useI18n();
  return ({ publisher }: McpMarketServer, long = false) =>
    t(`mcp.by_${publisher.kind}${long && publisher.kind !== 'unverified' ? '_verified' : ''}`, { name: publisher.name });
}

/** Where it runs, and whether it needs a key. */
export function WayTags({ ways }: { ways: McpWay[] }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  const keys = ways[0] && keysOf(ways[0]);
  const unsaid = ways[0]?.kind === 'address' ? 'mcp.sign_in_unsaid' : 'mcp.keys_unsaid';
  return (
    <div className="mcp-tags">
      {ways.map(({ kind }) => (
        <Tag key={kind} icon={kind === 'program' ? Monitor : Globe}>
          {t(`mcp.at_${kind}`)}
        </Tag>
      ))}
      {keys && (
        <Tag tone={keys.kind === 'needed' ? 'plain' : 'over'} icon={keys.kind === 'unsaid' ? undefined : KeyRound}>
          {keys.kind === 'unsaid' ? t(unsaid) : t(`mcp.keys_${keys.kind}`, { count: keys.count })}
        </Tag>
      )}
    </div>
  );
}

/** Why something cannot be added. It is no mistake of the user, so it is not red. */
export function Why({ children }: { children: ReactNode }) {
  return (
    <p className="mcp-why">
      <Info size={16} aria-hidden />
      <span>{children}</span>
    </p>
  );
}

export function WhyNot({ refusal }: { refusal: McpRefusal }) {
  const { t } = useI18n();
  return <Why>{t(`mcp.no_${refusal}`)}</Why>;
}

/** Nothing is installed from here, only shown where to get it. */
export function Lacking({ runner }: { runner: Runner }) {
  const { t } = useI18n();
  const { name, page } = RUNNER_PAGES[runner];
  return (
    <Why>
      {t('mcp.lacks', { runner, name })} <OutLink href={page}>{t('mcp.get', { name })}</OutLink>
    </Why>
  );
}

/** A command or an address, exactly as it is. Long ones break, so that nothing is hidden at the side. */
export function Exact({ label, text, isLine = false }: { label: string; text: string; isLine?: boolean }) {
  const { names } = useKit();
  return (
    <pre className={`${names.raw} mcp-command`} role="group" aria-label={label}>
      {isLine ? <Command text={text} /> : text}
    </pre>
  );
}

/** A server on the list. The service has covered what was typed. */
export const shownOf = ({ reach, origin }: ToolServer): McpShown => ({
  place: reach.kind === 'program' ? reach.line : reach.url,
  with: origin?.with ?? [],
});

/** The whole command or address, and what goes with it. The label belongs to the first one. */
export function Whole({ label, shown }: { label: string; shown: McpShown }) {
  const { t } = useI18n();
  return (
    <>
      <Exact label={label} text={shown.place} isLine={!/^https?:/i.test(shown.place)} />
      {shown.with.length > 0 && <Exact label={t('mcp.with')} text={shown.with.join('\n')} />}
    </>
  );
}

export function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mcp-part">
      <h3>{title}</h3>
      {children}
    </section>
  );
}

/** What the directory says about an entry. What is not given is called unknown. */
export function Facts({ server }: { server: McpMarketServer }) {
  const { t, ago } = useI18n();
  const publisher = usePublisher();
  const { version, published, licence, source } = server;
  const unknown = t('mcp.unknown');
  const rows: [string, ReactNode][] = [
    ['publisher', publisher(server, true)],
    ['version', published ? t('mcp.version_since', { version, time: ago(published) }) : version || unknown],
    ['licence', licence ?? unknown],
    ['source', source ? <OutLink href={source}>{shortAddress(source)}</OutLink> : unknown],
  ];
  return (
    <dl className="facts">
      {rows.map(([name, value]) => (
        <div key={name}>
          <dt>{t(`mcp.fact_${name}`)}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
