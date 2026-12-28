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
import { Btn, Field } from '../kit';
import { SheetBody } from '../Sheet';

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
  const around = useFamily().around(project);
  return (
    <>
      <SheetBody>
        <form
          id="project-settings"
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
              <Btn icon={Package} onClick={() => tools.open({ kind: 'packages', project })}>
                {t('packages.title')}
              </Btn>
            </div>
          </div>
          <div className="card stack">
            <div className="form">
              <Field label={t('project.name')}>
                <input value={draft.name} onChange={(event) => change({ name: event.target.value })} />
              </Field>
              {!around && (
                <Field label={t('project.group')} hint={t('project.group_hint')}>
                  <PickField
                    label={t('project.group')}
                    options={groups}
                    value={draft.group}
                    onChange={(group) => change({ group })}
                  />
                </Field>
              )}
            </div>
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
              <label className="pick">
                <input
                  type="checkbox"
                  checked={draft.pinned}
                  onChange={(event) => change({ pinned: event.target.checked })}
                />
                {t('project.pinned')}
              </label>
            )}
            <AiChoices draft={draft} change={change} />
          </div>
          <div className="card">
            <HookChoice project={project} />
          </div>
        </form>
      </SheetBody>
      <footer className="window-f">
        <Btn kind="remove" className="window-aside" icon={Trash2} busy={busy === 'remove'} onClick={remove}>
          {t('project.remove')}
        </Btn>
        <Btn type="submit" form="project-settings" kind="primary" busy={busy === 'save'} disabled={!valid}>
          {t('common.save')}
        </Btn>
      </footer>
    </>
  );
}
