import { ChevronRight } from 'lucide-react';
import { useState } from 'react';
import type { ChatMessage, ToolReason } from '../../api/types';
import { useI18n } from '../../i18n';
import { toolResult, type Live } from '../../logic/chatAnswers';
import { HoverCard } from '../../parts/HoverCard';
import { useKit } from '../../parts/kit';
import { STEPS } from '../../parts/results';
import { Unfold } from '../../parts/Unfold';
import { Command } from '../code';

const OWN = [
  'read_file', 'find_files', 'search_code', 'commits', 'show_commit', 'line_history', 'disk_usage',
  'project_status', 'preview_integration', 'conflicts', 'board', 'ci_runs', 'ci_log', 'quotas', 'talks', 'talk', 'ask_talk', 'propose_git',
];

function Lookup({ item, saved }: { item: Live['used'][number]; saved?: ToolReason | null }) {
  const { t } = useI18n();
  const { Tag, names } = useKit();
  const [open, setOpen] = useState(false);
  const { label, reason, choices, detail } = toolResult(t, item, saved);
  // A server that could not be reached reports the reason instead.
  const missing = item.server !== null && item.tool === 'connect' && !reason;
  const isGit = item.server === null && item.tool === 'propose_git';
  const name = missing
    ? t('looked.no_server', { server: item.server! })
    : item.server !== null
      ? `${item.server} · ${item.tool}`
      : OWN.includes(item.tool)
        ? t(`looked.${item.tool}`)
        : item.tool;
  const about = missing ? t(`error.${item.about}`) : item.about.replace(/[\r\n\t]+/g, ' ');
  const tag = (
    <Tag {...STEPS[item.outcome]}>
      {label}
      {reason && <ChevronRight className="looked-arrow" size={12} aria-hidden />}
    </Tag>
  );
  return (
    <li>
      <div className="looked-row">
        <span className={names.muted}>{name}</span>
        {about && (missing ? <span>{about}</span> : <code title={item.about}>{isGit ? <Command text={about} /> : about}</code>)}
        {label && !missing && (reason ? (
          <HoverCard
            label={reason}
            link={
              <button type="button" aria-description={reason} aria-expanded={open} onClick={() => setOpen(!open)}>
                {tag}
              </button>
            }
          />
        ) : tag)}
      </div>
      <Unfold>
        {open && reason && (
          <div className="looked-reason">
            <span>{reason}</span>
            {choices?.map((path) => <code key={path} data-copyable>{path}</code>)}
            {detail && <span data-copyable>{detail}</span>}
          </div>
        )}
      </Unfold>
    </li>
  );
}

interface Props {
  used: Live['used'] | undefined;
  reasons?: ChatMessage['reasons'];
  live?: boolean;
}

/** What the model looked up and did, so that everybody can see what an answer is based on. */
export function Looked({ used, reasons, live = false }: Props) {
  const { t } = useI18n();
  const { Disclose } = useKit();
  if (!used?.length) return null;
  const title = t('looked.title', { count: used.length });
  const list = (
    <ul className="looked" aria-label={title}>
      {used.map((item, at) => <Lookup key={at} item={item} saved={reasons?.[at]} />)}
    </ul>
  );
  if (live) return list;
  return (
    <div className="looked-before">
      <Disclose summary={title}>{list}</Disclose>
    </div>
  );
}
