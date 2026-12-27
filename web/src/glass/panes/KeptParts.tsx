import { Archive, ArchiveRestore, History, Rewind, ShieldCheck, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { useI18n } from '../../i18n';
import { useBackups, useStashes } from '../../logic/branches';
import { useMenu } from '../../logic/menu';
import { useStashMenu } from '../../logic/menus';
import { useTools } from '../../logic/tools';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { Btn, Empty, Problem } from '../kit';
import { Gliding } from '../../parts/Gliding';
import type { PartProps } from './BranchesPane';

export function Stashes({ project, status, refresh, head }: PartProps) {
  const { t, ago } = useI18n();
  const { showRight } = useFrame();
  const state = useStashes(project, status, refresh);
  const { stashes, message, setMessage, push, pop, drop, busy, canPush } = state;
  const menu = useMenu();
  const entries = useStashMenu(state);
  const [index, setIndex] = useState(0);
  const all = stashes.data ?? [];
  const chosen = all.find((stash) => stash.index === index) ?? all[0];
  return (
    <Columns
      left={
        <>
          {head}
          <p className="muted">{t('stash.hint')}</p>
          <form
            className="inline"
            onSubmit={(event) => {
              event.preventDefault();
              void push();
            }}
          >
            <input
              className="inp"
              disabled={!canPush}
              value={message}
              placeholder={t('stash.placeholder')}
              aria-label={t('stash.placeholder')}
              onChange={(event) => setMessage(event.target.value)}
            />
            <Btn type="submit" busy={busy === 'push'} disabled={!canPush}>
              {t('stash.push')}
            </Btn>
          </form>
          {!canPush && <p className="missing">{t('stash.nothing')}</p>}
          {stashes.error && <Problem error={stashes.error} onRetry={stashes.reload} />}
          <Gliding className="rows" aria-label={t('stash.title')} hidden={!all.length}>
            {all.map((stash) => (
              <li key={all.length - stash.index} onContextMenu={(event) => menu.open(event, stash.message, entries(stash))}>
                <button
                  type="button"
                  className="pickrow"
                  aria-current={stash === chosen || undefined}
                  onClick={() => {
                    setIndex(stash.index);
                    showRight();
                  }}
                >
                  <span className="two">
                    <span className="name">{stash.message}</span>
                    <span className="small muted">{ago(stash.date)}</span>
                  </span>
                </button>
              </li>
            ))}
          </Gliding>
        </>
      }
      rightKey={String(chosen?.index)}
      rightLabel={t('stash.title')}
      right={
        chosen ? (
          <>
            <h2 data-copyable>{chosen.message}</h2>
            <p className="muted">{ago(chosen.date)}</p>
            <div className="row">
              <Btn kind="primary" icon={ArchiveRestore} busy={busy === 'pop'} onClick={() => pop(chosen)}>
                {t('stash.pop')}
              </Btn>
              <Btn kind="remove" icon={Trash2} onClick={() => drop(chosen)}>
                {t('stash.drop')}
              </Btn>
            </div>
          </>
        ) : (
          <Empty icon={Archive} title={t('stash.empty')}>
            <p className="muted">{t('stash.hint')}</p>
          </Empty>
        )
      }
    />
  );
}

export function Backups({ project, status, refresh, head }: PartProps) {
  const { t, ago, dateTime } = useI18n();
  const { showRight } = useFrame();
  const { backups, shown, describe, restore, busy } = useBackups(project, status, refresh);
  const tools = useTools();
  const [id, setId] = useState<string | null>(null);
  const chosen = shown.find((backup) => backup.id === id) ?? shown[0];
  return (
    <Columns
      left={
        <>
          {head}
          <p className="muted">{t('backup.hint')}</p>
          <div className="row">
            <Btn icon={Rewind} onClick={() => tools.open({ kind: 'steps', project })}>
              {t('steps.title')}
            </Btn>
          </div>
          {backups.error && <Problem error={backups.error} onRetry={backups.reload} />}
          <Gliding className="rows" aria-label={t('backup.title')} hidden={!shown.length}>
            {shown.map((backup) => (
              <li key={backup.id}>
                <button
                  type="button"
                  className="pickrow"
                  aria-current={backup === chosen || undefined}
                  onClick={() => {
                    setId(backup.id);
                    showRight();
                  }}
                >
                  <span className="two">
                    <span className="name">
                      {t(`backup.before_${backup.action}`)} {backup.branch}
                    </span>
                    <span className="small muted">
                      {ago(backup.time)} · {backup.subject}
                    </span>
                  </span>
                </button>
              </li>
            ))}
          </Gliding>
        </>
      }
      rightKey={chosen?.id}
      rightLabel={t('backup.title')}
      right={
        chosen ? (
          <>
            <h2>
              {t(`backup.before_${chosen.action}`)} {chosen.branch}
            </h2>
            <p className="muted">{dateTime(chosen.time)}</p>
            <div className="card stack">
              <p>{describe(chosen)}</p>
              <p className="mono prose muted">{chosen.commit}</p>
            </div>
            <div className="row">
              <Btn kind="primary" icon={History} busy={busy === 'restore'} onClick={() => restore(chosen)}>
                {t('backup.restore')}
              </Btn>
            </div>
          </>
        ) : (
          <Empty icon={ShieldCheck} title={t('backup.empty')}>
            <p className="muted">{t('backup.hint')}</p>
          </Empty>
        )
      }
    />
  );
}
