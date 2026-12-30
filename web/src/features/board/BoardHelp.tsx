import { CircleHelp, Copy } from 'lucide-react';
import { useState } from 'react';
import { useI18n } from '../../i18n';
import { MARKS } from '../../lib/boardMarks';
import { toClipboard } from '../../lib/clipboard';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import './board.css';

/** How conversations get to their place, for people who did not invent it. */
export function BoardHelp() {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);
  const { Button, Window } = useKit();
  return (
    <>
      <span data-tour="board-help">
        <Button kind="quiet" icon={CircleHelp} onClick={() => setOpen(true)}>
          {t('board_help.button')}
        </Button>
      </span>
      {open && (
        <Window title={t('board_help.title')} wide onClose={() => setOpen(false)}>
          <Content />
        </Window>
      )}
    </>
  );
}

function Content() {
  const { t } = useI18n();
  const { notify } = useShell();
  const { IconButton, Card, names } = useKit();
  const rule = t('board_help.rule');
  const copy = async () => {
    await toClipboard(rule);
    notify({ tone: 'ok', title: t('menu.copied') });
  };
  const list = (names: string[]) => (
    <ul className="board-rules">
      {names.map((name) => (
        <li key={name}>{t(`board_help.${name}`)}</li>
      ))}
    </ul>
  );
  return (
    <>
      <Card title={t('board_help.from')}>{list(['talks_with_permission', 'from_files', 'from_own', 'from_trash'])}</Card>
      <Card title={t('board_help.move')}>{list(['move_drag', 'move_open', 'move_review', 'move_order', 'move_find', 'move_unsorted'])}</Card>
      <Card title={t('tab.tasks')}>{list(['tasks_start', 'tasks_waiting'])}</Card>
      <Card title={t('board_help.marks')}>
        <p>{t('board_help.marks_text')}</p>
        <table className="board-marks">
          <thead>
            <tr>
              <th scope="col">{t('board_help.mark')}</th>
              <th scope="col">{t('board_help.lane')}</th>
            </tr>
          </thead>
          <tbody>
            {MARKS.map(({ stage, marks }) => (
              <tr key={stage}>
                <td>
                  {marks.map((mark) => (
                    <code key={mark}>[{mark}]</code>
                  ))}
                </td>
                <td>{t(`board.stage_${stage}`)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p>{t('board_help.marks_weight')}</p>
        <p>{t('board_help.marks_free')}</p>
        <p className={names.muted}>{t('board_help.rename')}</p>
      </Card>
      <Card title={t('board_help.files')}>
        <p>{t('board_help.files_text')}</p>
        <pre className={names.raw}>{t('board_help.files_example')}</pre>
        {list(['files_plan', 'finish_file_card', 'files_store'])}
      </Card>
      <Card title={t('board_help.without')}>
        {list(['without_answered', 'without_steps', 'without_resting', 'without_left'])}
      </Card>
      <Card title={t('board_help.talks')}>{list(['talks_ways', 'talks_state', 'talks_desks', 'talks_lamps', 'talks_clash', 'talks_who', 'talks_models'])}</Card>
      <Card title={t('sharing.label')}>{list(['sharing_read', 'sharing_once', 'sharing_ask', 'sharing_settings'])}</Card>
      <Card title={t('board_help.agent')}>
        <p>{t('board_help.agent_text')}</p>
        <p className={names.raw}>{rule}</p>
        <div className={names.row}>
          <IconButton icon={Copy} label={t('menu.copy')} onClick={() => void copy()} />
        </div>
      </Card>
    </>
  );
}
