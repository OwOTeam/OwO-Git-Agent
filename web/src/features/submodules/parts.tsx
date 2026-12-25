import { LockOpen, Server as ServerIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Address as Contact, Offer, Submodule } from '../../api/submodules';
import { useI18n, type Translate } from '../../i18n';
import { hurdleOf } from '../../lib/submodules';
import { useKit } from '../../parts/kit';
import { Address } from '../Address';

/** Why a submodule stays where it is. */
export function reasonOf(one: Submodule, t: Translate): string | null {
  const hurdle = hurdleOf(one);
  if (hurdle === 'problem') return t(`submodules.problem_${one.problem}`);
  if (hurdle === 'changes') {
    const rest = one.changed > one.changes.length ? ['…'] : [];
    return t('submodules.stuck_changes', { count: one.changed, files: [...one.changes, ...rest].join(', ') });
  }
  return hurdle && t(`submodules.stuck_${hurdle}`);
}

/** What is contacted, and what is unusual about it. */
export function Server({ address, elsewhere }: { address: Contact; elsewhere: boolean }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  return (
    <>
      <Address text={address.url} label={t('submodules.copy_address')} />
      {(elsewhere || !address.encrypted) && (
        <div className="submodule-marks">
          {elsewhere && (
            <Tag tone="warning" icon={ServerIcon}>
              {t('submodules.elsewhere', { host: address.host })}
            </Tag>
          )}
          {!address.encrypted && (
            <Tag tone="warning" icon={LockOpen}>
              {t('submodules.not_encrypted')}
            </Tag>
          )}
        </div>
      )}
    </>
  );
}

/** Where the typed address leads, or why it does not work. Read aloud as soon as it is known. */
export function Offered({ offer, children }: { offer: Offer | undefined; children?: ReactNode }) {
  const { t } = useI18n();
  const { Note, names } = useKit();
  return (
    <div className="submodule-offer" role="status">
      {offer?.address && (
        <div className="submodule-from">
          <p>{t('submodules.leads_to')}</p>
          <Server address={offer.address} elsewhere={offer.elsewhere} />
          {offer.written && (
            <p className={names.muted} data-copyable>
              {t('submodules.written', { url: offer.written })}
            </p>
          )}
          {children}
        </div>
      )}
      {offer?.problem && <Note>{t(`submodules.problem_${offer.problem}`)}</Note>}
    </div>
  );
}

/** Where it comes from. What is unusual about the address stands next to it. */
export function Origin({ one }: { one: Submodule }) {
  const { t } = useI18n();
  const { names } = useKit();
  const shown = one.offered ?? one.address;
  if (!shown) return null;
  return (
    <div className="submodule-from">
      {one.offered && <p>{t('submodules.new_address')}</p>}
      <Server address={shown} elsewhere={one.elsewhere} />
      {one.offered && one.address && (
        <p className={names.muted} data-copyable>
          {t('submodules.old_address', { url: one.address.url })}
        </p>
      )}
      {one.written && (
        <p className={names.muted} data-copyable>
          {t('submodules.written', { url: one.written })}
        </p>
      )}
    </div>
  );
}
