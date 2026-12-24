import { CircleHelp, Copy } from 'lucide-react';
import { useState } from 'react';
import { useI18n } from '../../i18n';
import { MARKS } from '../../lib/boardMarks';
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
      <Button kind="quiet" icon={CircleHelp} onClick={() => setOpen(true)}>
        {t('board_help.button')}
      </Button>
      {open && (
        <Window title={t('board_help.title')} wide onClose={() => setOpen(false)}>
          <Content />
        </Window>
      )}
    </>
  );
}

function Content() {
  const { t, language } = useI18n();
  const { notify } = useShell();
  const { Button, Card, names } = useKit();
  const word = language === 'zh-CN' ? 1 : 0;
  const rule = t('board_help.rule');
  const copy = async () => {
    await navigator.clipboard.writeText(rule);
    notify({ tone: 'ok', title: t('menu.copied') });
  };
  return (
    <>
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
                  {marks.map((pair) => (
                    <code key={pair[0]}>[{pair[word]}]</code>
                  ))}
                </td>
                <td>{t(`board.stage_${stage}`)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className={names.muted}>{t('board_help.rename')}</p>
      </Card>
      <Card title={t('board_help.without')}>
        <ul className="board-rules">
          {['answered', 'steps', 'resting', 'left'].map((name) => (
            <li key={name}>{t(`board_help.without_${name}`)}</li>
          ))}
        </ul>
      </Card>
      <Card title={t('board_help.agent')}>
        <p>{t('board_help.agent_text')}</p>
        <p className={names.raw}>{rule}</p>
        <div className={names.row}>
          <Button icon={Copy} onClick={() => void copy()}>
            {t('menu.copy')}
          </Button>
        </div>
      </Card>
      <Card title={t('board_help.own')}>
        <p>{t('board_help.own_text')}</p>
      </Card>
    </>
  );
}
