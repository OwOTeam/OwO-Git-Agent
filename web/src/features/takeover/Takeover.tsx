import { FilePlus2, FolderSearch, Plus, ShieldCheck, Undo2, type LucideIcon } from 'lucide-react';
import { useI18n } from '../../i18n';
import type { Workspace } from '../../logic/Root';
import { useTakeOver, useTakeover } from '../../logic/takeover';
import { useKit } from '../../parts/kit';
import { FolderField } from '../FolderField';
import { FirstCommit } from './FirstCommit';
import './takeover.css';

/** From a folder without Git to the first commit. */
export function Takeover({ workspace }: { workspace: Workspace }) {
  const { current, close } = useTakeover();
  if (!current) return null;
  if ('project' in current) return <FirstCommit key={current.project.id} project={current.project} onClose={close} />;
  return <TakeOver key={current.folder} folder={current.folder} workspace={workspace} onClose={close} />;
}

/** What a user wants to know before agreeing. */
const FACTS: [string, LucideIcon][] = [
  ['adds', FilePlus2],
  ['no_commit', ShieldCheck],
  ['undo', Undo2],
];

function TakeOver({ folder, workspace, onClose }: { folder: string; workspace: Workspace; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Field, Loading, Problem, Window, names } = useKit();
  const state = useTakeOver(folder, workspace);
  const { outlook, obstacle } = state;
  return (
    <Window
      title={t('takeover.title')}
      stays={state.busy !== null}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t('common.cancel')}</Button>
          <Button kind="primary" disabled={!state.canTake} busy={state.busy === 'take'} onClick={() => void state.take()}>
            {t('takeover.do')}
          </Button>
        </>
      }
    >
      <form
        className="takeover-folder"
        onSubmit={(event) => {
          event.preventDefault();
          state.look();
        }}
      >
        <Field label={t('add.folder')} hint={t('takeover.folder_hint')}>
          <FolderField
            data-focus={folder ? undefined : true}
            value={state.folder}
            placeholder={t('add.folder_example')}
            onText={state.setFolder}
            onPick={state.pick}
          />
        </Field>
        <Button type="submit" icon={FolderSearch} busy={state.looking} disabled={!state.canLook}>
          {t('takeover.look')}
        </Button>
      </form>
      <div className={names.stack} aria-live="polite">
        {outlook.error && <Problem error={outlook.error} onRetry={outlook.reload} />}
        {state.looking && <Loading label={t('takeover.looking')} />}
        {obstacle && <Obstacle {...obstacle} busy={state.busy === 'add'} onAdd={state.addInstead} />}
        {outlook.data && !obstacle && (
          <>
            <ul className="takeover-facts">
              {FACTS.map(([name, Icon]) => (
                <li key={name}>
                  <Icon size={18} aria-hidden />
                  <span>{t(`takeover.${name}`)}</span>
                </li>
              ))}
            </ul>
            <Field label={t('takeover.branch')} hint={t('takeover.branch_hint')}>
              <input
                className={names.input}
                value={state.branch}
                spellCheck={false}
                onChange={(event) => state.setBranch(event.target.value)}
              />
            </Field>
          </>
        )}
      </div>
    </Window>
  );
}

interface ObstacleProps {
  code: string;
  repositories: string[];
  busy: boolean;
  onAdd: (paths: string[]) => void;
}

/** Why it is not done here, and what to do instead. */
function Obstacle({ code, repositories, busy, onAdd }: ObstacleProps) {
  const { t } = useI18n();
  const { Button, Note, names } = useKit();
  return (
    <>
      <Note>{t(`error.${code}`)}</Note>
      {repositories.length > 0 && (
        <div className="takeover-instead">
          <ul className={names.mono} aria-label={t('takeover.repositories')}>
            {repositories.map((path) => (
              <li key={path}>{path}</li>
            ))}
          </ul>
          <Button icon={Plus} busy={busy} onClick={() => onAdd(repositories)}>
            {t('takeover.add_instead', { count: repositories.length })}
          </Button>
        </div>
      )}
    </>
  );
}
