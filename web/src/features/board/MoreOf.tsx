import { Ellipsis } from 'lucide-react';
import type { WorkActor } from '../../api/types';
import { useI18n } from '../../i18n';
import { talkName } from '../../logic/cardWords';
import type { TalkMenu } from '../../logic/talkMenu';
import { useKit } from '../../parts/kit';
import './talks.css';

/** The same as a right click on its line, for everybody who does not try that. */
export function MoreOf({ actor, menu }: { actor: WorkActor; menu: TalkMenu }) {
  const { t } = useI18n();
  const { IconButton } = useKit();
  if (!menu.has(actor)) return null;
  const label = t('git.more_of', { name: talkName(actor, t) });
  return (
    <span className="actor__more">
      <IconButton icon={Ellipsis} label={label} onClick={(event) => menu.show(event, actor)} />
    </span>
  );
}
