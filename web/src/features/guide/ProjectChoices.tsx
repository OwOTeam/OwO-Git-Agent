import { useEffect, useId, useMemo, useRef } from 'react';
import { useI18n } from '../../i18n';
import { projectFolders, type AddProjects } from '../../logic/projects';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';
import { Found } from '../Found';
import './guide.css';

/** The choice is about new projects only. Existing projects stay visible, but cannot be chosen. */
export function ProjectChoices({ state }: { state: AddProjects }) {
  const { t } = useI18n();
  const { Button, Card, names } = useKit();
  const { found, fresh, chosen, busy } = state;
  const folders = useMemo(() => projectFolders(found ?? []), [found]);
  const id = useId();
  const heading = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (found) heading.current?.scrollIntoView({ block: 'nearest' });
  }, [found]);

  const list = (
    <Gliding as="div" className="guide-found" tabIndex={state.listFocus}>
      {folders.map(([folder, items]) => (
        <fieldset key={folder} data-key={folder}>
          {folder && <legend className={`mono ${names.muted}`}>{folder}</legend>}
          {items.map(({ path, name, added }) => (
            <label key={path} className={names.check} title={path}>
              <Tick
                type="checkbox"
                checked={added || chosen.has(path)}
                disabled={added}
                busy={!added && busy !== null}
                onChange={() => state.toggle(path)}
              />
              <span>
                <strong data-copyable>{name}</strong>
                {added && <span className={names.muted}> · {t('add.already')}</span>}
              </span>
            </label>
          ))}
        </fieldset>
      ))}
    </Gliding>
  );

  // Keep the existing answers for empty folders, missing drives and already listed projects.
  if (!fresh) return <Found state={state}>{list}</Found>;
  return (
    <Card>
      <div className={`${names.row} guide-choices`} ref={heading}>
        <span id={id} role="status">
          <strong>{t('add.selection', { selected: chosen.size, total: fresh })}</strong>
        </span>
        <Button kind="quiet" disabled={busy !== null || chosen.size === fresh} onClick={state.selectAll}>
          {t('add.select_all')}
        </Button>
        <Button kind="quiet" disabled={busy !== null || !chosen.size} onClick={state.clear}>
          {t('add.clear')}
        </Button>
      </div>
      <div role="group" aria-labelledby={id}>{list}</div>
    </Card>
  );
}
