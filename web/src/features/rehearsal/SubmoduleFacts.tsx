import { FolderOpen, TriangleAlert } from 'lucide-react';
import type { Step, Unpushed } from '../../api/submodules';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useShell } from '../../logic/shell';
import { useOpenSubmodule } from '../../logic/submoduleOpen';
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
      <p>{steps.every(({ from, to }) => from && to)
        ? t('rehearse.submodules', { count: steps.length })
        : t('rehearse.submodule_changes')}</p>
      <Lines items={steps.map(say)} />
      {steps.some((step) => step.to) && <p className={names.muted}>{t('rehearse.submodules_later')}</p>}
    </div>
  );
}

/** Whoever gets the project cannot download these. */
export function UnpushedSubmodules({ unpushed, project }: { unpushed: Unpushed[]; project?: Project }) {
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
      {project && <ToSubmodules project={project} paths={unpushed.slice(0, SHOWN).map(({ path }) => path)} />}
    </div>
  );
}

/** Leaves the question, and shows the submodule like any other project. */
function ToSubmodules({ project, paths }: { project: Project; paths: string[] }) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const { question } = useShell();
  const { open, busy } = useOpenSubmodule(project);
  const go = async (path: string) => {
    if (await open(path)) question?.answer(null);
  };
  return (
    <div className={names.row}>
      {paths.map((path) => (
        <Button key={path} icon={FolderOpen} busy={busy === path} onClick={() => void go(path)}>
          {paths.length > 1 ? t('submodules.open_name', { path }) : t('rehearse.to_submodule')}
        </Button>
      ))}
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
