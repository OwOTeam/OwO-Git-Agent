import { TriangleAlert } from 'lucide-react';
import type { Step, Unpushed } from '../../api/submodules';
import { useI18n } from '../../i18n';
import { shortened } from '../../logic/submodules';
import { useKit } from '../../parts/kit';
import './rehearsal.css';

/** More would push the buttons out of sight. */
const SHOWN = 5;

/** Submodules that the project wants at another commit afterwards. Their folders do not change by themselves. */
export function MovedSubmodules({ steps }: { steps: Step[] }) {
  const { t } = useI18n();
  const { names } = useKit();
  if (!steps.length) return null;
  const say = ({ path, from, to }: Step) => {
    if (!from) return t('rehearse.submodule_new', { path, to: shortened(to) });
    if (!to) return t('rehearse.submodule_gone', { path });
    return t('rehearse.submodule_moves', { path, from: shortened(from), to: shortened(to) });
  };
  return (
    <div className="rehearsal__submodules">
      <p>{t('rehearse.submodules', { count: steps.length })}</p>
      <Lines items={steps.map(say)} />
      {steps.some((step) => step.to) && <p className={names.muted}>{t('rehearse.submodules_later')}</p>}
    </div>
  );
}

/** Whoever gets the project cannot download these. */
export function UnpushedSubmodules({ unpushed }: { unpushed: Unpushed[] }) {
  const { t } = useI18n();
  const { names } = useKit();
  if (!unpushed.length) return null;
  return (
    <div className="rehearsal__submodules">
      <p className="rehearsal__alarm">
        <TriangleAlert size={16} aria-hidden /> <span>{t('rehearse.unpushed', { count: unpushed.length })}</span>
      </p>
      <Lines items={unpushed.map(({ path, commits }) => t('rehearse.unpushed_commits', { path, count: commits }))} />
      <p className={names.muted}>{t('rehearse.unpushed_hint')}</p>
    </div>
  );
}

function Lines({ items }: { items: string[] }) {
  const { t } = useI18n();
  const rest = items.length - SHOWN;
  return (
    <ul>
      {items.slice(0, SHOWN).map((item) => (
        <li key={item} data-copyable>
          {item}
        </li>
      ))}
      {rest > 0 && <li>{t('rehearse.more_files', { count: rest })}</li>}
    </ul>
  );
}
