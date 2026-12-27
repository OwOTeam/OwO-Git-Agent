import type { Nickname } from '../../lib/nicknames';

interface Props {
  nick: Nickname;
  id?: string;
  className?: string;
}

/** A desk's nickname, isolated so RTL scripts never reorder adjacent text. */
export function DeskNick({ nick, id, className }: Props) {
  return (
    <bdi id={id} className={className ? `desk-nick ${className}` : 'desk-nick'} dir={nick.dir} lang={nick.lang} translate="no">
      {nick.text}
    </bdi>
  );
}
