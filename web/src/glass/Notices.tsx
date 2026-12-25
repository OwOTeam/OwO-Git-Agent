import { X } from 'lucide-react';
import { useI18n } from '../i18n';
import { useShell } from '../logic/shell';
import { OnTop } from '../parts/OnTop';
import { MESSAGES } from '../parts/results';
import { Btn, Icon, IconBtn, RawText } from './kit';

const LOOKS = { good: 'good', plain: 'plain', warning: 'late', problem: 'failed' };

export function Notices() {
  const { t } = useI18n();
  const { notices, dismiss, unfold } = useShell();
  return (
    <OnTop>
      {notices.map((notice) => {
        const { icon, tone } = MESSAGES[notice.tone];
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
              <p>{notice.title}</p>
              <RawText text={notice.detail} open={notice.open} onToggle={(open) => unfold(notice, open)} />
              {notice.action && (
                <Btn
                  onClick={() => {
                    notice.action?.run();
                    dismiss(notice.id);
                  }}
                >
                  {notice.action.label}
                </Btn>
              )}
            </div>
            <IconBtn icon={X} label={t('common.dismiss')} onClick={() => dismiss(notice.id)} />
          </div>
        );
      })}
    </OnTop>
  );
}
