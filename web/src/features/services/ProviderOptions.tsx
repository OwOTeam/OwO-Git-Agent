import type { Provider } from '../../api/types';
import { useI18n } from '../../i18n';
import { paidBy } from '../../lib/usage';

const PAID = [
  ['plan', 'services.subscriptions'],
  ['key', 'services.keys'],
  ['own', 'services.own'],
] as const;

/** Providers for a `<select>`, by what the user pays with. */
export function ProviderOptions({ all, refuses }: { all: Provider[]; refuses?: (provider: Provider) => boolean }) {
  const { t } = useI18n();
  return PAID.map(([by, title]) => {
    const those = all.filter((item) => paidBy(item) === by);
    return (
      those.length > 0 && (
        <optgroup key={by} label={t(title)}>
          {those.map((item) => (
            <option key={item.id} value={item.id} disabled={refuses?.(item)}>
              {item.name}
            </option>
          ))}
        </optgroup>
      )
    );
  });
}
