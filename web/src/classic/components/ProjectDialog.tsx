import { ChartPie, FolderOpen, Package, Trash2 } from 'lucide-react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useLogo } from '../../logic/logo';
import { useProjectSettings } from '../../logic/projects';
import { useTools } from '../../logic/tools';
import { useFamily } from '../../logic/trees';
import { Address } from '../../features/Address';
import { LogoChoices } from '../../features/pictures';
import { AiChoices } from '../../features/AiChoices';
import { HookChoice } from '../../features/secrets/HookChoice';
import { PickField } from '../../parts/PickField';
import { Button, Dialog, Field } from './ui';

interface Props {
  project: Project;
  groups: string[];
  onClose: () => void;
  onChanged: () => Promise<void>;
}

export function ProjectDialog({ project, groups, onClose, onChanged }: Props) {
  const { t } = useI18n();
  const { draft, change, valid, save, remove, openFolder, busy } = useProjectSettings(project, onChanged, onClose);
  const logo = useLogo(project);
  const tools = useTools();
  const around = useFamily().around(project);
  return (
    <Dialog
      title={project.name}
      onClose={onClose}
      footer={
        <>
          <Button tone="remove" icon={Trash2} className="push-left" busy={busy === 'remove'} onClick={remove}>
            {t('project.remove')}
          </Button>
          <Button onClick={onClose}>{t('common.cancel')}</Button>
          <Button tone="primary" busy={busy === 'save'} disabled={!valid} onClick={save}>
            {t('common.save')}
          </Button>
        </>
      }
    >
      <div className="path-line">
        <Address text={project.path} label={t('project.copy_path')} />
        <Button icon={FolderOpen} onClick={openFolder}>
          {t('project.open_folder')}
        </Button>
        <Button icon={ChartPie} onClick={() => tools.open({ kind: 'storage', project })}>
          {t('storage.title')}
        </Button>
        <Button icon={Package} onClick={() => tools.open({ kind: 'packages', project })}>
          {t('packages.title')}
        </Button>
      </div>
      <Field label={t('project.name')}>
        <input className="input" value={draft.name} onChange={(event) => change({ name: event.target.value })} />
      </Field>
      {!around && (
        <Field label={t('project.group')} hint={t('project.group_hint')}>
          <PickField
            className="input"
            label={t('project.group')}
            options={groups}
            value={draft.group}
            onChange={(group) => change({ group })}
          />
        </Field>
      )}
      {logo.data && logo.data.candidates.length > 0 && (
        <LogoChoices
          project={project}
          candidates={logo.data.candidates}
          value={draft.logo.kind === 'auto' ? { kind: 'file', path: logo.data.candidates[0]! } : draft.logo}
          onChange={(choice) => change({ logo: choice })}
        />
      )}
      {around ? (
        <p className="muted">{t('submodules.stays_below', { project: around.name })}</p>
      ) : (
        <label className="check">
          <input
            type="checkbox"
            checked={draft.pinned}
            onChange={(event) => change({ pinned: event.target.checked })}
          />
          {t('project.pinned')}
        </label>
      )}
      <AiChoices draft={draft} change={change} />
      <HookChoice project={project} />
    </Dialog>
  );
}
