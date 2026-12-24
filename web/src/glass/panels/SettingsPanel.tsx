import { RefreshCw } from 'lucide-react';
import type { ReactNode } from 'react';
import type { InterfaceId, Language, Motion, Provider, Theme } from '../../api/types';
import { LANGUAGES, useI18n } from '../../i18n';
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
import { Btn, Field, Loading, Problem, Seg } from '../kit';

export function SettingsPanel() {
  const { t } = useI18n();
  const { section, openSettings } = useShell();
  return (
    <>
      <Seg<SettingsSection>
        tabs="settings-panel"
        label={t('settings.title')}
        value={section ?? 'general'}
        options={SECTIONS.map((id) => ({ id, label: t(`settings.${id}`) }))}
        onChange={openSettings}
      />
      <div id="settings-panel" role="tabpanel" aria-label={t(`settings.${section ?? 'general'}`)} className="stack">
        {(section ?? 'general') === 'general' && <General />}
        {section === 'models' && <Models />}
        {section === 'usage' && <UsageSettings />}
        {section === 'signing' && <SigningSettings />}
        {section === 'skills' && <SkillsSettings />}
        {section === 'board' && <TalkSourceSettings />}
      </div>
    </>
  );
}

/** A name on the left and its control on the right. Saved at once. */
function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="choice">
      <strong>{label}</strong>
      {children}
      {hint && <p className="small muted">{hint}</p>}
    </div>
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
      <div className="card">
        <Row label={t('settings.interface')} hint={t('settings.interface_hint')}>
          <Seg<InterfaceId>
            label={t('settings.interface')}
            value={settings.interface}
            options={[
              { id: 'glass', label: t('settings.interface_glass') },
              { id: 'classic', label: t('settings.interface_classic') },
            ]}
            onChange={(id) => saveSettings({ interface: id })}
          />
        </Row>
        <Row label={t('settings.theme')}>
          <Seg<Theme>
            label={t('settings.theme')}
            value={settings.theme}
            options={[
              { id: 'system', label: t('settings.theme_system') },
              { id: 'light', label: t('settings.theme_light') },
              { id: 'dark', label: t('settings.theme_dark') },
            ]}
            onChange={(theme) => saveSettings({ theme })}
          />
        </Row>
        <Row label={t('settings.motion')} hint={t('settings.motion_hint')}>
          <Seg<Motion>
            label={t('settings.motion')}
            value={settings.motion}
            options={[
              { id: 'system', label: t('settings.theme_system') },
              { id: 'on', label: t('settings.motion_on') },
              { id: 'off', label: t('settings.motion_off') },
            ]}
            onChange={(motion) => saveSettings({ motion })}
          />
        </Row>
      </div>
      <div className="card">
        <Row label={t('settings.language')}>
          <select
            className="inp"
            aria-label={t('settings.language')}
            value={language}
            onChange={(event) => saveSettings({ language: event.target.value as Language })}
          >
            {languages}
          </select>
        </Row>
        <Row label={t('settings.commit_language')} hint={t('settings.commit_language_hint')}>
          <select
            className="inp"
            aria-label={t('settings.commit_language')}
            value={settings.commit_language}
            onChange={(event) => saveSettings({ commit_language: event.target.value as Language })}
          >
            {languages}
          </select>
        </Row>
        <Row label={t('settings.fetch')} hint={t('settings.fetch_hint')}>
          <select
            className="inp"
            aria-label={t('settings.fetch')}
            value={settings.fetch_minutes}
            onChange={(event) => saveSettings({ fetch_minutes: Number(event.target.value) })}
          >
            {[0, 5, 15, 30, 60].map((minutes) => (
              <option key={minutes} value={minutes}>
                {minutes ? t('settings.fetch_every', { count: minutes }) : t('settings.fetch_off')}
              </option>
            ))}
          </select>
        </Row>
        <Row label={t('settings.confirm_changes')} hint={t('settings.confirm_changes_hint')}>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            aria-label={t('settings.confirm_changes')}
            checked={settings.confirm_changes}
            onChange={(event) => saveSettings({ confirm_changes: event.target.checked })}
          />
        </Row>
      </div>
      <DesktopSettings />
      <UpdateSettings />
      <div className="card">
        <Row label={t('settings.guide')} hint={t('settings.guide_hint')}>
          <Btn
            onClick={() => {
              openSettings(null);
              guide.go('welcome');
            }}
          >
            {t('settings.guide_open')}
          </Btn>
        </Row>
        <Folders />
        <Row label={t('settings.service')} hint={t('settings.quit_hint')}>
          <Btn onClick={quit}>{t('settings.quit')}</Btn>
        </Row>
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
      <div className="card stack">
        <Field label={t('models.provider')} hint={t('models.intro')}>
          <select value={provider.id} onChange={(event) => choose(event.target.value)}>
            <optgroup label={t('models.main')}>{options(main)}</optgroup>
            <optgroup label={t('models.other')}>{options(other)}</optgroup>
          </select>
        </Field>
      </div>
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
      className="card stack"
      onSubmit={(event) => {
        event.preventDefault();
        void form.save();
      }}
    >
      <div className="row">
        <span className="small muted">{t(provider.local ? 'models.local' : 'models.cloud')}</span>
        {inUse && <span className="tag ok">{t('models.in_use')}</span>}
        {!provider.primary && <span className="tag open">{t('models.untested')}</span>}
      </div>
      {!form.hasKeys && (
        <Field label={t('models.key')} hint={form.keyHint}>
          <input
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
            list="model-names"
            value={form.model}
            spellCheck={false}
            onChange={(event) => form.setModel(event.target.value)}
          />
          <Btn icon={RefreshCw} busy={busy === 'models'} onClick={form.loadModels}>
            {t('models.load')}
          </Btn>
        </span>
      </Field>
      <datalist id="model-names">
        {models.map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>
      {models.length > 0 && (
        <p className="small muted" role="status">
          {t('models.loaded', { count: models.length })}
        </p>
      )}
      <Field label={t('models.url')} hint={t('models.url_hint')}>
        <input
          value={form.url}
          spellCheck={false}
          placeholder={provider.base_url || 'https://…/v1'}
          onChange={(event) => form.setUrl(event.target.value)}
        />
      </Field>
      <div className="row">
        <Btn className="end" busy={busy === 'test'} onClick={form.test}>
          {t('models.test')}
        </Btn>
        <Btn type="submit" kind="primary" busy={busy === 'save'}>
          {t(inUse ? 'common.save' : 'models.use')}
        </Btn>
      </div>
    </form>
  );
}
