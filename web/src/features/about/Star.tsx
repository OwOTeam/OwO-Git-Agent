import { Coffee, LogIn, Star as StarIcon } from 'lucide-react';
import { useRef } from 'react';
import { useI18n } from '../../i18n';
import { NAME } from '../../lib/version';
import { DONATE, REPOSITORY } from '../../logic/about';
import { useStar, useStarWindow, type StarProblem } from '../../logic/star';
import { useKeepsake } from '../../logic/thanks';
import { useKit } from '../../parts/kit';
import { LinkButton, OutLink } from '../../parts/OutLink';
import { starIn } from '../thanks/play';

/** Gives this program a star, and takes it back. */
export function Star() {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const { starred, busy, change } = useStar();
  const row = useRef<HTMLDivElement>(null);
  return (
    <>
      <div ref={row} className={`about-star ${names.row}`} data-starred={starred || undefined}>
        <Button icon={StarIcon} busy={busy} label={starred ? t('star.given_long') : undefined} onClick={() => change(starIn(row.current!))}>
          {t(starred ? 'star.given' : 'star.give')}
        </Button>
      </div>
      <KeepsakeSwitch />
    </>
  );
}

/** Puts away what stays of a star in the office. Without a star there is nothing. */
function KeepsakeSwitch() {
  const { t } = useI18n();
  const { Choice } = useKit();
  const { hasStar, isShown, show } = useKeepsake();
  if (!hasStar) return null;
  return (
    <Choice label={t('star.keepsake')} hint={t('star.keepsake_hint')}>
      <input type="checkbox" role="switch" className="switch" aria-label={t('star.keepsake')} checked={isShown} onChange={(event) => void show(event.target.checked)} />
    </Choice>
  );
}

interface Props {
  /** Why it cannot be given in here. `null` if it can. */
  problem: StarProblem | null;
  /** It came up without a click, so it can be sent away for good. */
  byItself: boolean;
}

export function StarWindow({ problem, byItself }: Props) {
  const { t } = useI18n();
  const { Button, Note, Window, names } = useKit();
  const { busy, give, leaves, answer, have, signIn, close } = useStarWindow(byItself);
  const row = useRef<HTMLDivElement>(null);
  const footer = (byItself || problem) && (
    <>
      {byItself && (
        <Button kind="quiet" onClick={answer}>
          {t('star.never')}
        </Button>
      )}
      {/* Also for whoever comes back from the page of GitHub. */}
      {problem && (
        <Button kind="quiet" onClick={() => have(starIn(row.current!))}>
          {t('star.have')}
        </Button>
      )}
    </>
  );
  return (
    <Window title={t('star.title', { name: NAME })} stays={byItself} onClose={close} footer={footer || undefined}>
      <div className={names.stack}>
        {problem && problem !== 'github_signed_out' && <Note>{t(`error.${problem}`)}</Note>}
        <p>{t('star.text')}</p>
        <div ref={row} className={names.row}>
          {problem ? (
            <LinkButton href={REPOSITORY} icon={StarIcon} onOpen={leaves}>
              {t('star.open')}
            </LinkButton>
          ) : (
            <Button kind="primary" icon={StarIcon} busy={busy} onClick={() => give(starIn(row.current!))}>
              {t('star.give')}
            </Button>
          )}
          <OutLink href={DONATE} icon={Coffee}>
            Buy Me a Coffee
          </OutLink>
        </div>
        {problem && <p className={names.muted}>{t('star.where')}</p>}
        {problem && problem !== 'github_refused' && (
          <div className={names.row}>
            <Button kind="quiet" icon={LogIn} onClick={signIn}>
              {t('github.sign_in')}
            </Button>
            <span className={names.muted}>{t('star.sign_in')}</span>
          </div>
        )}
      </div>
    </Window>
  );
}
