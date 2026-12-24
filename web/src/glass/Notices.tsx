import { Check, CircleAlert, TriangleAlert, X } from 'lucide-react';
import { useI18n } from '../i18n';
import { useShell } from '../logic/shell';
import { OnTop } from '../parts/OnTop';
import { Btn, Icon, IconBtn, RawText } from './kit';

/** Red is for what failed, orange for what waits for a decision. */
const LOOKS = {
  ok: { icon: Check, look: 'plain' },
  attention: { icon: TriangleAlert, look: 'late' },
  problem: { icon: CircleAlert, look: 'failed' },
};

export function Notices() {
  const { t } = useI18n();
  const { notices, dismiss } = useShell();
  return (
    <OnTop className="notices">
      {notices.map((notice) => {
        const { icon, look } = LOOKS[notice.tone];
        return (
          <div key={notice.id} className="notice glass thick raised enter" role={notice.tone === 'problem' ? 'alert' : 'status'}>
            <span className={`glyph ${look}`}>
              <Icon of={icon} />
            </span>
            <div>
              <p>{notice.title}</p>
              <RawText text={notice.detail} />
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
