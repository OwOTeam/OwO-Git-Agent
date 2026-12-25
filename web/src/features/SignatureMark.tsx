import { BadgeCheck, ShieldAlert, ShieldOff, ShieldQuestion } from 'lucide-react';
import { useI18n } from '../i18n';
import type { Mark } from '../lib/signature';
import type { Checked } from '../logic/signatures';
import { useKit, type Tone } from '../parts/kit';

const LOOKS = {
  verified: { tone: 'good', icon: BadgeCheck },
  warning: { tone: 'warning', icon: ShieldQuestion },
  problem: { tone: 'problem', icon: ShieldAlert },
  none: { tone: 'plain', icon: ShieldOff },
} as const satisfies Record<Mark['tone'], { tone: Tone; icon: unknown }>;

/** "Verified" in green, as on GitHub. In lists, unsigned stays quiet. */
export function SignatureMark({ checked, quiet }: { checked: Checked | undefined; quiet?: boolean }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  if (!checked || (quiet && checked.mark.tone === 'none')) return null;
  const { mark } = checked;
  const look = LOOKS[mark.tone];
  return (
    <Tag tone={look.tone} icon={look.icon} title={t(mark.reason, { reason: mark.github ?? '' })}>
      {t(mark.label)}
    </Tag>
  );
}

/** The label with what it means beside it, and below who signed with which key. */
export function SignatureLine({ checked }: { checked: Checked | undefined }) {
  const { t } = useI18n();
  const { names } = useKit();
  if (!checked) return null;
  const { signature, mark } = checked;
  return (
    <div className="signature">
      <div className="signature__state">
        <SignatureMark checked={checked} />
        <span className={names.muted}>{t(mark.reason, { reason: mark.github ?? '' })}</span>
      </div>
      {(signature.signer || signature.key) && (
        <span className={names.muted}>
          {signature.signer}
          {signature.signer && signature.key && ' · '}
          {signature.key && <span className={names.mono}>{signature.key.slice(-16)}</span>}
        </span>
      )}
    </div>
  );
}
