import { Coffee, Loader2, LogIn, Star as StarIcon } from 'lucide-react';
import { useI18n } from '../../i18n';
import { NAME } from '../../lib/version';
import { DONATE, REPOSITORY } from '../../logic/about';
import { useStar, useStarWindow, type StarProblem } from '../../logic/star';
import { useKit } from '../../parts/kit';
import { LinkButton, OutLink } from '../../parts/OutLink';

/** Gives this program a star, and takes it back. */
export function Star() {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const { starred, busy, change } = useStar();
  return (
    <div className={`about-star ${names.row}`} data-starred={starred || undefined} data-busy={busy || undefined}>
      {/* A button that is busy cannot be pressed and loses the focus, and then the window could not give it back. */}
      <Button icon={busy ? Loader2 : StarIcon} label={starred ? t('star.given_long') : undefined} onClick={change}>
        {t(starred ? 'star.given' : 'star.give')}
      </Button>
    </div>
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
  const { busy, give, leaves, answer, signIn, close } = useStarWindow(byItself);
  const footer = byItself && (
    <>
      <Button kind="quiet" onClick={answer}>
        {t('star.never')}
      </Button>
      {problem && (
        <Button kind="quiet" onClick={answer}>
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
        <div className={names.row}>
          {problem ? (
            <LinkButton href={REPOSITORY} icon={StarIcon} onOpen={leaves}>
              {t('star.open')}
            </LinkButton>
          ) : (
            <Button kind="primary" icon={StarIcon} busy={busy} onClick={give}>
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
