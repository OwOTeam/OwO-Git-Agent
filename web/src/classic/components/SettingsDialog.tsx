import { CheckCircle2, Compass, Power, RefreshCw } from 'lucide-react';
import type { InterfaceId, Language, Provider, Theme } from '../../api/types';
import { LANGUAGES, useI18n } from '../../i18n';
import { onTabKeys } from '../../lib/tabKeys';
import { useGuide } from '../../logic/guide';
import { useProviderForm, useProviders, useQuit } from '../../logic/models';
import { SECTIONS, useShell, type SettingsSection } from '../../logic/shell';
import { SigningSettings } from '../../features/SigningSettings';
import { TalkSourceSettings } from '../../features/board/TalkSources';
import { DesktopSettings } from '../../features/DesktopSettings';
import { ProviderKeys } from '../../features/ProviderKeys';
import { Folders } from '../../features/Folders';
import { SkillsSettings } from '../../features/SkillsSettings';
import { UsageSettings } from '../../features/usage/UsageSettings';
import { UpdateSettings } from '../../features/UpdateSettings';
import { Badge, Button, Dialog, Field, Loading, Problem } from './ui';

interface Props {
  section: SettingsSection;
  onSection: (section: SettingsSection) => void;
  onClose: () => void;
}

export function SettingsDialog({ section, onSection, onClose }: Props) {
  const { t } = useI18n();
  return (
    <Dialog title={t('settings.title')} size="large" onClose={onClose}>
      <div className="tabs" role="tablist" aria-label={t('settings.title')} onKeyDown={onTabKeys}>
        {SECTIONS.map((name) => (
          <button
            key={name}
            type="button"
            role="tab"
            tabIndex={section === name ? 0 : -1}
            aria-selected={section === name}
            onClick={() => onSection(name)}
          >
            {t(`settings.${name}`)}
          </button>
        ))}
      </div>
      <div role="tabpanel" aria-label={t(`settings.${section}`)} className="settings">
        {section === 'general' && <General />}
        {section === 'models' && <Models />}
        {section === 'usage' && <UsageSettings />}
        {section === 'signing' && <SigningSettings />}
        {section === 'skills' && <SkillsSettings />}
        {section === 'board' && <TalkSourceSettings />}
      </div>
    </Dialog>
  );
}

function General() {
  const { t, language } = useI18n();
  const { settings, saveSettings, openSettings } = useShell();
  const guide = useGuide();
  const quit = useQuit();
  const languages = LANGUAGES.map((item) => (
    <option key={item.id} value={item.id} lang={item.id}>
      {item.name}
    </option>
  ));
  return (
    <>
      <fieldset className="choices">
        <legend>{t('settings.interface')}</legend>
        {(['glass', 'classic'] as InterfaceId[]).map((id) => (
          <label key={id}>
            <input
              type="radio"
              name="interface"
              checked={settings.interface === id}
              onChange={() => saveSettings({ interface: id })}
            />
            {t(`settings.interface_${id}`)}
          </label>
        ))}
      </fieldset>
      <fieldset className="choices">
        <legend>{t('settings.theme')}</legend>
        {(['system', 'light', 'dark'] as Theme[]).map((theme) => (
          <label key={theme}>
            <input
              type="radio"
              name="theme"
              checked={settings.theme === theme}
              onChange={() => saveSettings({ theme })}
            />
            {t(`settings.theme_${theme}`)}
          </label>
        ))}
      </fieldset>
      <Field label={t('settings.language')}>
        <select
          className="input"
          value={language}
          onChange={(event) => saveSettings({ language: event.target.value as Language })}
        >
          {languages}
        </select>
      </Field>
      <Field label={t('settings.commit_language')} hint={t('settings.commit_language_hint')}>
        <select
          className="input"
          value={settings.commit_language}
          onChange={(event) => saveSettings({ commit_language: event.target.value as Language })}
        >
          {languages}
        </select>
      </Field>
      <Field label={t('settings.fetch')} hint={t('settings.fetch_hint')}>
        <select
          className="input"
          value={settings.fetch_minutes}
          onChange={(event) => saveSettings({ fetch_minutes: Number(event.target.value) })}
        >
          {[0, 5, 15, 30, 60].map((minutes) => (
            <option key={minutes} value={minutes}>
              {minutes ? t('settings.fetch_every', { count: minutes }) : t('settings.fetch_off')}
            </option>
          ))}
        </select>
      </Field>
      <div className="field">
        <label className="check">
          <input
            type="checkbox"
            checked={settings.confirm_changes}
            onChange={(event) => saveSettings({ confirm_changes: event.target.checked })}
          />
          {t('settings.confirm_changes')}
        </label>
        <span className="field__hint">{t('settings.confirm_changes_hint')}</span>
      </div>
      <DesktopSettings />
      <UpdateSettings />
      <Folders />
      <div className="callout">
        <p>{t('settings.guide_hint')}</p>
        <Button
          icon={Compass}
          onClick={() => {
            openSettings(null);
            guide.go('welcome');
          }}
        >
          {t('settings.guide_open')}
        </Button>
      </div>
      <div className="callout">
        <p>{t('settings.quit_hint')}</p>
        <Button icon={Power} onClick={quit}>
          {t('settings.quit')}
        </Button>
      </div>
    </>
  );
}

function Models() {
  const { t } = useI18n();
  const { providers, provider, choose, main, other, isUsed } = useProviders();
  if (providers.error && !provider) return <Problem error={providers.error} onRetry={providers.reload} />;
  if (!provider) return <Loading />;
  const options = (list: Provider[]) =>
    list.map((item) => (
      <option key={item.id} value={item.id}>
        {item.name}
        {isUsed(item) ? ` (${t('models.in_use')})` : ''}
      </option>
    ));
  return (
    <>
      <p className="muted">{t('models.intro')}</p>
      <Field label={t('models.provider')}>
        <select className="input" value={provider.id} onChange={(event) => choose(event.target.value)}>
          <optgroup label={t('models.main')}>{options(main)}</optgroup>
          <optgroup label={t('models.other')}>{options(other)}</optgroup>
        </select>
      </Field>
      <ProviderForm key={provider.id} provider={provider} onSaved={providers.reload} />
      {provider.keys.some((key) => key.place !== 'environment') && (
        <ProviderKeys provider={provider} onSaved={providers.reload} />
      )}
    </>
  );
}

function ProviderForm({ provider, onSaved }: { provider: Provider; onSaved: () => Promise<void> }) {
  const { t } = useI18n();
  const form = useProviderForm(provider, onSaved);
  const { busy, inUse, models } = form;
  return (
    <form
      className="stack"
      onSubmit={(event) => {
        event.preventDefault();
        void form.save();
      }}
    >
      <p className="inline">
        <Badge tone={provider.local ? 'success' : 'primary'}>{t(provider.local ? 'models.local' : 'models.cloud')}</Badge>
        {inUse && (
          <Badge tone="success">
            <CheckCircle2 size={12} aria-hidden /> {t('models.in_use')}
          </Badge>
        )}
        {!provider.primary && <span className="muted">{t('models.untested')}</span>}
      </p>
      {!form.hasKeys && (
        <Field label={t('models.key')} hint={form.keyHint}>
          <input
            className="input mono"
            type="password"
            autoComplete="off"
            value={form.key}
            onChange={(event) => form.setKey(event.target.value)}
          />
        </Field>
      )}
      <Field label={t('models.model')} hint={t('models.model_hint')}>
        <span className="inline">
          <input
            className="input mono"
            list="model-names"
            value={form.model}
            spellCheck={false}
            onChange={(event) => form.setModel(event.target.value)}
          />
          <Button icon={RefreshCw} busy={busy === 'models'} onClick={form.loadModels}>
            {t('models.load')}
          </Button>
        </span>
      </Field>
      <datalist id="model-names">
        {models.map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>
      {models.length > 0 && <p className="hint">{t('models.loaded', { count: models.length })}</p>}
      <Field label={t('models.url')} hint={t('models.url_hint')}>
        <input
          className="input mono"
          value={form.url}
          spellCheck={false}
          placeholder={provider.base_url || 'https://…/v1'}
          onChange={(event) => form.setUrl(event.target.value)}
        />
      </Field>
      <p className="inline inline--end">
        <Button busy={busy === 'test'} onClick={form.test}>
          {t('models.test')}
        </Button>
        <Button type="submit" tone="primary" busy={busy === 'save'}>
          {t(inUse ? 'common.save' : 'models.use')}
        </Button>
      </p>
    </form>
  );
}
