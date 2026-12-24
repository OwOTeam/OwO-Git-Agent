import { ChartPie, FolderOpen, Trash2 } from 'lucide-react';
import type { AiPolicy, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useLogo } from '../../logic/logo';
import { useProjectSettings } from '../../logic/projects';
import { useTools } from '../../logic/tools';
import { Address } from '../../features/Address';
import { LogoChoices } from '../../features/pictures';
import { HookChoice } from '../../features/secrets/HookChoice';
import { Btn, Field } from '../kit';

interface Props {
  project: Project;
  groups: string[];
  onClose: () => void;
  onChanged: () => Promise<void>;
}

export function ProjectPanel({ project, groups, onClose, onChanged }: Props) {
  const { t } = useI18n();
  const { draft, change, valid, save, remove, openFolder, busy } = useProjectSettings(project, onChanged, onClose);
  const logo = useLogo(project);
  const tools = useTools();
  return (
    <form
      className="stack"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <div className="card stack">
        <Address text={project.path} label={t('project.copy_path')} />
        <div className="row">
          <Btn icon={FolderOpen} onClick={openFolder}>
            {t('project.open_folder')}
          </Btn>
          <Btn icon={ChartPie} onClick={() => tools.open({ kind: 'storage', project })}>
            {t('storage.title')}
          </Btn>
        </div>
      </div>
      <div className="card stack">
        <div className="form">
          <Field label={t('project.name')}>
            <input value={draft.name} onChange={(event) => change({ name: event.target.value })} />
          </Field>
          <Field label={t('project.group')} hint={t('project.group_hint')}>
            <input
              list="project-groups"
              value={draft.group}
              onChange={(event) => change({ group: event.target.value })}
            />
          </Field>
        </div>
        <datalist id="project-groups">
          {groups.map((group) => (
            <option key={group} value={group} />
          ))}
        </datalist>
        {logo.data && logo.data.candidates.length > 0 && (
          <LogoChoices
            project={project}
            candidates={logo.data.candidates}
            value={draft.logo.kind === 'auto' ? { kind: 'file', path: logo.data.candidates[0]! } : draft.logo}
            onChange={(choice) => change({ logo: choice })}
          />
        )}
        <label className="pick">
          <input
            type="checkbox"
            checked={draft.pinned}
            onChange={(event) => change({ pinned: event.target.checked })}
          />
          {t('project.pinned')}
        </label>
        <Field label={t('project.ai')} hint={t('project.ai_hint')}>
          <select value={draft.ai_policy} onChange={(event) => change({ ai_policy: event.target.value as AiPolicy })}>
            {(['ask', 'allow', 'local_only'] as const).map((policy) => (
              <option key={policy} value={policy}>
                {t(`project.ai_${policy}`)}
              </option>
            ))}
          </select>
        </Field>
      </div>
      <div className="card">
        <HookChoice project={project} />
      </div>
      <div className="line">
        <Btn kind="remove" icon={Trash2} busy={busy === 'remove'} onClick={remove}>
          {t('project.remove')}
        </Btn>
        <Btn type="submit" kind="primary" busy={busy === 'save'} disabled={!valid}>
          {t('common.save')}
        </Btn>
      </div>
    </form>
  );
}
