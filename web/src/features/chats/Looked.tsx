import type { Used } from '../../api/types';
import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';
import { STEPS } from '../../parts/results';
import { Command } from '../code';

const OWN = [
  'read_file', 'find_files', 'search_code', 'commits', 'show_commit', 'line_history', 'disk_usage',
  'project_status', 'preview_integration', 'conflicts', 'board', 'ci_runs', 'ci_log', 'quotas', 'talks', 'talk', 'propose_git',
];

/** What the model looked up and did, so that everybody can see what an answer is based on. */
export function Looked({ used, live = false }: { used: Used[] | undefined; live?: boolean }) {
  const { t } = useI18n();
  const { Disclose, Tag, names } = useKit();
  if (!used?.length) return null;
  const list = (
    <ul className="looked" aria-label={t('looked.title', { count: used.length })}>
      {used.map((item, at) => {
        // A server that could not be reached reports the reason instead.
        const missing = item.server !== null && item.tool === 'connect';
        const isGit = item.server === null && item.tool === 'propose_git';
        const name = missing
          ? t('looked.no_server', { server: item.server! })
          : item.server !== null
            ? `${item.server} · ${item.tool}`
            : OWN.includes(item.tool)
              ? t(`looked.${item.tool}`)
              : item.tool;
        const about = missing ? t(`error.${item.about}`) : item.about.replace(/\s+/g, ' ');
        return (
          <li key={at}>
            <span className={names.muted}>{name}</span>
            {about && (missing ? <span>{about}</span> : <code title={item.about}>{isGit ? <Command text={about} /> : about}</code>)}
            {item.outcome !== 'done' && !missing && (
              <Tag {...STEPS[item.outcome]}>{t(`task.outcome_${item.outcome}`)}</Tag>
            )}
          </li>
        );
      })}
    </ul>
  );
  if (live) return list;
  return (
    <div className="looked-before">
      <Disclose summary={t('looked.title', { count: used.length })}>{list}</Disclose>
    </div>
  );
}
