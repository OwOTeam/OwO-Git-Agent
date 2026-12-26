import { Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';
import type { Provider, ProviderKey } from '../api/types';
import { useI18n } from '../i18n';
import { useKeyForm, useKeys } from '../logic/keys';
import { Gliding } from '../parts/Gliding';
import { useKit } from '../parts/kit';
import { Tick } from '../parts/Tick';
import './work.css';

interface Props {
  provider: Provider;
  onSaved: () => Promise<void>;
}

/** The keys that are stored for a provider, and which one is used. */
export function ProviderKeys({ provider, onSaved }: Props) {
  const { t } = useI18n();
  const { Button, Card, IconButton, names } = useKit();
  const { busy, name, isUsed, use, remove } = useKeys(provider, onSaved);
  const [editing, edit] = useState<ProviderKey | 'new' | null>(null);
  const several = provider.keys.length > 1;
  const describe = (key: ProviderKey) => (
    <span className="provider-keys__text">
      <span className="provider-keys__name">{name(key)}</span>
      <span className={names.muted}>{t(`models.kept_${key.place}`)}</span>
    </span>
  );
  return (
    <Card title={t('models.keys')}>
      <p className={names.muted}>{t(several ? 'models.keys_choose' : 'models.keys_text')}</p>
      <Gliding className="provider-keys" aria-label={t('models.keys')}>
        {provider.keys.map((key) => (
          <li key={key.id}>
            {several ? (
              <label className={names.check}>
                <Tick
                  type="radio"
                  name="provider-key"
                  checked={isUsed(key)}
                  busy={busy !== null}
                  onChange={() => void use(key)}
                />
                {describe(key)}
              </label>
            ) : (
              describe(key)
            )}
            {key.place !== 'environment' && (
              <span className="provider-keys__actions">
                <IconButton icon={Pencil} label={t('models.key_change', { name: name(key) })} onClick={() => edit(key)} />
                <IconButton
                  icon={Trash2}
                  label={t('models.key_remove', { name: name(key) })}
                  busy={busy === key.id}
                  onClick={() => void remove(key)}
                />
              </span>
            )}
          </li>
        ))}
      </Gliding>
      <div className={names.row}>
        <Button icon={Plus} onClick={() => edit('new')}>
          {t('models.key_add')}
        </Button>
      </div>
      {editing && (
        <KeyWindow
          provider={provider}
          old={editing === 'new' ? null : editing}
          title={editing === 'new' ? t('models.key_add') : t('models.key_change', { name: name(editing) })}
          onSaved={onSaved}
          onClose={() => edit(null)}
        />
      )}
    </Card>
  );
}

function KeyWindow({ provider, old, title, onSaved, onClose }: Props & { old: ProviderKey | null; title: string; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Field, Window, names } = useKit();
  const form = useKeyForm(provider, old, onSaved, onClose);
  return (
    <Window
      title={title}
      onClose={onClose}
      footer={
        <Button kind="primary" busy={form.busy} disabled={!form.valid} onClick={() => void form.save()}>
          {t('common.save')}
        </Button>
      }
    >
      <Field label={t('models.key_alias')} hint={t('models.key_alias_hint')}>
        <input
          className={names.input}
          value={form.alias}
          maxLength={40}
          data-focus
          onChange={(event) => form.setAlias(event.target.value)}
        />
      </Field>
      <Field label={t('models.key')} hint={t(old ? 'models.key_keep' : 'models.key_missing')}>
        <input
          className={names.input}
          type="password"
          autoComplete="off"
          value={form.key}
          placeholder={old ? '••••••••' : ''}
          onChange={(event) => form.setKey(event.target.value)}
        />
      </Field>
    </Window>
  );
}
