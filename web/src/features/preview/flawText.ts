import { useI18n } from '../../i18n';
import type { Flaw } from '../../lib/figures/flaw';

/** Says in one sentence what is wrong with a formula or a diagram, and where. */
export function useFlawText() {
  const { t } = useI18n();
  return (what: 'formula' | 'diagram', { reason, line = 0, near = '' }: Flaw) => {
    const known = reason !== 'wrong' || near ? reason : line ? 'line' : 'failed';
    return t(`figure.${what}_${known}`, { line, near });
  };
}
