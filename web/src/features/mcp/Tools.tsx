import { X } from 'lucide-react';
import type { RemoteTool } from '../../api/types';
import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';
import '../chats/chats.css';
import '../usage/usage.css';

/** What a server offers, once it has answered. */
export function Tools({ tools }: { tools: RemoteTool[] | null }) {
  const { t } = useI18n();
  const { names } = useKit();
  if (!tools) return null;
  return (
    <section className={names.stack} role="status">
      <h3>{t('servers.works', { count: tools.length })}</h3>
      <ul className="looked">
        {tools.map((tool) => (
          <li key={tool.name}>
            <code>{tool.name}</code>
            <span className={names.muted}>{tool.about.split('\n')[0]}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Tools the user always allows, each to be asked about again. */
export function AllowedTools({ tools, onForbid }: { tools: string[]; onForbid: (tool: string) => void }) {
  const { t } = useI18n();
  const { IconButton, names } = useKit();
  if (tools.length === 0) return null;
  return (
    <section className={names.stack}>
      <h3>{t('servers.allowed')}</h3>
      <ul className="usage-list">
        {tools.map((tool) => (
          <li key={tool}>
            <code className="usage-list__text">{tool}</code>
            <IconButton icon={X} label={t('servers.forbid', { tool })} onClick={() => onForbid(tool)} />
          </li>
        ))}
      </ul>
    </section>
  );
}
