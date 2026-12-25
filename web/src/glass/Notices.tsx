import { X } from 'lucide-react';
import { useWithCard } from '../features/transfer/TransferCard';
import { useI18n } from '../i18n';
import { useShell, type Notice } from '../logic/shell';
import { OnTop } from '../parts/OnTop';
import { MESSAGES } from '../parts/results';
import { Btn, Icon, IconBtn, RawText } from './kit';

const LOOKS = { good: 'good', plain: 'plain', warning: 'late', problem: 'failed' };

export function Notices() {
  const { t } = useI18n();
  const { notices, dismiss, unfold } = useShell();
  const draw = (notice: Notice) => {
    const { icon, tone } = MESSAGES[notice.tone];
    const button = notice.action && (
      <Btn
        onClick={() => {
          notice.action?.run();
          dismiss(notice.id);
        }}
      >
        {notice.action.label}
      </Btn>
    );
    return (
      <div
        key={notice.id}
        className={`notice glass thick raised enter ${LOOKS[tone]}`}
        role={notice.tone === 'problem' ? 'alert' : 'status'}
        inert={notice.gone}
      >
        <span className={`glyph ${LOOKS[tone]}`}>
          <Icon of={icon} />
        </span>
        <div>
          <p className={notice.note && 'said-title'}>{notice.title}</p>
          {notice.note && <p className="said-note">{notice.note}</p>}
          {notice.text && <p>{notice.text}</p>}
          <RawText text={notice.detail} open={notice.open} onToggle={(open) => unfold(notice, open)} />
          {notice.foot ? (
            <div className="said-foot">
              <small>{notice.foot}</small>
              {button}
            </div>
          ) : (
            button
          )}
        </div>
        <IconBtn icon={X} label={t('common.dismiss')} onClick={() => dismiss(notice.id)} />
      </div>
    );
  };
  const all = useWithCard(notices, draw, {
    className: 'notice glass thick raised enter',
    picture: (icon, late) => (
      <span className={`glyph ${late ? 'late' : 'plain'}`}>
        <Icon of={icon} />
      </span>
    ),
  });
  return <OnTop>{all}</OnTop>;
}
