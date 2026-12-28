import { RotateCcw } from 'lucide-react';
import type { ModelUsage } from '../../api/types';
import { useI18n } from '../../i18n';
import { usePriceForm } from '../../logic/usage';
import { useKit } from '../../parts/kit';

interface Props {
  item: ModelUsage;
  onClose: () => void;
  onSaved: () => void;
}

/** What a model costs, as the provider of the user says. */
export function PriceWindow({ item, onClose, onSaved }: Props) {
  const { t } = useI18n();
  const { Button, Field, Window, names } = useKit();
  const form = usePriceForm(item, onSaved);
  return (
    <Window
      title={t('usage.price_title', { model: item.model })}
      onClose={onClose}
      footer={
        <>
          {item.own_price && (
            <Button icon={RotateCcw} busy={form.busy} onClick={() => void form.reset()}>
              {t('usage.price_reset')}
            </Button>
          )}
          <Button kind="primary" busy={form.busy} disabled={!form.valid} onClick={() => void form.save()}>
            {t('usage.save_price')}
          </Button>
        </>
      }
    >
      <p className={names.muted}>{t('usage.price_text')}</p>
      {form.fields.map(({ name, value, set }) => (
        <Field
          key={name}
          label={t(`usage.price_${name}`)}
          hint={name === 'cached' ? t('usage.price_cached_hint') : null}
        >
          <input
            className={names.input}
            inputMode="decimal"
            value={value}
            data-focus={name === 'input' || undefined}
            onChange={(event) => set(event.target.value)}
          />
        </Field>
      ))}
    </Window>
  );
}
