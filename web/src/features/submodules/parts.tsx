import { LockOpen, Server } from 'lucide-react';
import type { Submodule } from '../../api/submodules';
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

/** Where it comes from. What is unusual about the address stands next to it. */
export function Origin({ one }: { one: Submodule }) {
  const { t } = useI18n();
  const { Tag, names } = useKit();
  const shown = one.offered ?? one.address;
  if (!shown) return null;
  return (
    <div className="submodule-from">
      {one.offered && <p>{t('submodules.new_address')}</p>}
      <Address text={shown.url} label={t('submodules.copy_address')} />
      {(one.elsewhere || !shown.encrypted) && (
        <div className="submodule-marks">
          {one.elsewhere && (
            <Tag tone="warning" icon={Server}>
              {t('submodules.elsewhere', { host: shown.host })}
            </Tag>
          )}
          {!shown.encrypted && (
            <Tag tone="warning" icon={LockOpen}>
              {t('submodules.not_encrypted')}
            </Tag>
          )}
        </div>
      )}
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
