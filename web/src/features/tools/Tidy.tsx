import { ArrowDown, ArrowUp, ListChecks, Pencil } from 'lucide-react';
import { useState } from 'react';
import type { Project, TidyStep } from '../../api/types';
import { useI18n } from '../../i18n';
import { useTidy } from '../../logic/tidy';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';

const ACTIONS = ['keep', 'join', 'drop'] as const;

/** The list with everything that will happen. Nothing does before "Save". */
export function Tidy({ project, onClose }: { project: Project; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Empty, IconButton, Loading, Note, Problem, Window, names } = useKit();
  const tidy = useTidy(project, onClose);
  const { list, rows } = tidy;
  const [held, setHeld] = useState<number | null>(null);
  const none = list.error?.code === 'git_nothing_to_tidy' || (list.data && !list.data.commits.length);
  return (
    <Window
      title={t('git.tidy')}
      wide
      stays={tidy.changed}
      onClose={onClose}
      footer={
        rows.length > 0 && (
          <>
            <Button kind="quiet" onClick={tidy.reset}>
              {t('tidy.reset')}
            </Button>
            <Button onClick={onClose}>{t('common.cancel')}</Button>
            <Button kind="primary" busy={tidy.busy !== null} disabled={!tidy.canSave} onClick={() => void tidy.save()}>
              {t('tidy.apply')}
            </Button>
          </>
        )
      }
    >
      {none && <Empty icon={ListChecks} title={t('tidy.empty')} />}
      {list.error && !none && <Problem error={list.error} onRetry={list.reload} />}
      {list.loading && <Loading />}
      {rows.length > 0 && (
        <>
          <p className={names.muted}>{t('tidy.text')}</p>
          <Gliding as="ol" className="tidy" aria-label={t('git.tidy')}>
            {rows.map((row, at) => (
              <li
                key={row.commit}
                className={`tidy__row tidy__row--${row.action}`}
                draggable
                data-held={held === at || undefined}
                onDragStart={() => setHeld(at)}
                onDragEnd={() => setHeld(null)}
                onDragOver={(event) => {
                  event.preventDefault();
                  if (held !== null && held !== at) {
                    tidy.move(held, at);
                    setHeld(at);
                  }
                }}
              >
                <span className="tidy__order">
                  <IconButton
                    icon={ArrowUp}
                    label={t('tidy.up', { subject: row.subject })}
                    disabled={at === 0}
                    onClick={() => tidy.move(at, at - 1)}
                  />
                  <IconButton
                    icon={ArrowDown}
                    label={t('tidy.down', { subject: row.subject })}
                    disabled={at === rows.length - 1}
                    onClick={() => tidy.move(at, at + 1)}
                  />
                </span>
                <span className="tidy__text">
                  <span>{row.subject}</span>
                  <span className={names.muted}>
                    <span className={`${names.mono} no-break`}>{row.commit.slice(0, 8)}</span>
                    {row.message !== null && ` · ${t('tidy.reworded')}`}
                  </span>
                </span>
                <IconButton
                  icon={Pencil}
                  label={t('tidy.reword', { subject: row.subject })}
                  disabled={row.action !== 'keep'}
                  onClick={() => void tidy.reword(row)}
                />
                <select
                  className={names.input}
                  value={row.action}
                  aria-label={t('tidy.action', { subject: row.subject })}
                  onChange={(event) => tidy.setAction(row, event.target.value as TidyStep['action'])}
                >
                  {ACTIONS.map((action) => (
                    <option key={action} value={action} disabled={action === 'join' && !tidy.canJoin(at)}>
                      {t(`tidy.${action}`)}
                    </option>
                  ))}
                </select>
              </li>
            ))}
          </Gliding>
          {list.data?.more && <p className={names.muted}>{t('tidy.more')}</p>}
          {tidy.problem && <Note>{tidy.problem}</Note>}
        </>
      )}
    </Window>
  );
}
