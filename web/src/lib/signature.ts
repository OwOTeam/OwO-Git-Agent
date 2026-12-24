import type { Signature, Verdict } from '../api/types';

/** `verified` is the green label. `none` means: not signed at all. */
export interface Mark {
  tone: 'verified' | 'warning' | 'problem' | 'none';
  /** Keys of the texts. */
  label: string;
  reason: string;
  /** What GitHub said, for reasons without a text of their own. */
  github?: string;
}

/** Reasons that have a text. */
const KNOWN = [
  'unknown_key',
  'no_user',
  'unverified_email',
  'bad_email',
  'expired_key',
  'not_signing_key',
  'unknown_signature_type',
];

/**
 * Puts together what this computer found and what GitHub says. GitHub decides
 * where it was asked: it is what others see. Damage found here comes first,
 * though, because it concerns the content.
 */
export function markOf(signature: Signature, verdict?: Verdict): Mark {
  const mark = (tone: Mark['tone'], name: string, github?: string): Mark => ({
    tone,
    label: `signature.${name}`,
    reason: `signature.${name}_reason`,
    github,
  });
  if (signature.state === 'unsigned') return mark('none', 'unsigned');
  if (signature.state === 'bad') return mark('problem', 'bad');
  if (signature.state === 'revoked') return mark('problem', 'revoked');
  if (verdict?.verified) return { ...mark('verified', 'verified'), reason: 'signature.github_verified' };
  if (verdict) {
    const reason = KNOWN.includes(verdict.reason) ? verdict.reason : 'other';
    return { ...mark('warning', 'unverified', verdict.reason), reason: `signature.github_${reason}` };
  }
  if (signature.state === 'good') return mark('verified', 'verified');
  return mark('warning', signature.state === 'expired' ? 'expired' : 'unknown');
}
