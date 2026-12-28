import { useLayoutEffect, useState } from 'react';
import { NoticeAction } from '../features/NoticeAction';
import { ReserveNotice } from '../features/Reserve';
import { useWithCard } from '../features/transfer/TransferCard';
import { useI18n } from '../i18n';
import { noticeCutoff, useWindowNotices } from '../lib/notices';
import { openPanel } from '../lib/windows';
import { useShell, type Notice } from '../logic/shell';
import { CloseButton } from '../parts/CloseButton';
import { OnTop } from '../parts/OnTop';
import { MESSAGES } from '../parts/results';
import { Icon, RawText } from './kit';

const LOOKS = { good: 'good', plain: 'plain', warning: 'late', problem: 'failed' };

export function Notices() {
  const { t } = useI18n();
  const { notices, dismiss, unfold } = useShell();
  // The sheet is a sibling, not a native dialog. It keeps its element while shut.
  const [sheet, setSheet] = useState<number | null>(null);
  useLayoutEffect(() => {
    const shown = Boolean(openPanel());
    if (shown !== (sheet !== null)) setSheet(shown ? noticeCutoff(notices) : null);
  });
  const visible = useWindowNotices(notices);
  const draw = (notice: Notice) => {
    const { icon, tone } = MESSAGES[notice.tone];
    const button = notice.action && <NoticeAction action={notice.action} dismiss={() => dismiss(notice.id)} />;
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
          {notice.reserve && <ReserveNotice reserve={notice.reserve} />}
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
        {!notice.reserve && <CloseButton label={t('common.dismiss')} onClick={() => dismiss(notice.id)} />}
      </div>
    );
  };
  const all = useWithCard(sheet === null ? visible : visible.filter(({ id }) => id > sheet), draw, {
    className: 'notice glass thick raised enter',
    picture: (icon, late) => (
      <span className={`glyph ${late ? 'late' : 'plain'}`}>
        <Icon of={icon} />
      </span>
    ),
  });
  return <OnTop key={sheet ?? 'page'}>{all}</OnTop>;
}
