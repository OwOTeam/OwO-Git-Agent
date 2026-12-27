import { Power } from 'lucide-react';
import type { InterfaceId, Language, Theme } from '../../api/types';
import { LANGUAGES, useI18n } from '../../i18n';
import { onTabKeys } from '../../lib/tabKeys';
import { SERVICE_HINT, useQuit } from '../../logic/models';
import { SECTIONS, settingsLabel, useShell, type SettingsSection } from '../../logic/shell';
import { About } from '../../features/about/About';
import { Feedback } from '../../features/Feedback';
import { useBrings } from '../../parts/useBrings';
import { useTabRow } from '../../parts/useTabRow';
import { Permissions, type ProjectList } from '../../features/Permissions';
import { SigningSettings } from '../../features/SigningSettings';
import { TalkSourceSettings } from '../../features/board/TalkSources';
import { DesktopSettings } from '../../features/DesktopSettings';
import { LampSetting } from '../../features/lamps/LampSetting';
import { LeakSettings } from '../../features/leaks/LeakSettings';
import { McpSettings } from '../../features/mcp/McpSettings';
import { Folders } from '../../features/Folders';
import { GuideSettings } from '../../features/guide/GuideSettings';
import { QueueSettings } from '../../features/queue/QueueSettings';
import { TakeoverSetting } from '../../features/takeover/Entries';
import { SkillsSettings } from '../../features/SkillsSettings';
import { AiServices } from '../../features/services/AiServices';
import { UsageSettings } from '../../features/usage/UsageSettings';
import { ShellSetting } from '../../features/terminal/ShellSetting';
import { UpdateSettings } from '../../features/UpdateSettings';
import { Button, Dialog, Field } from './ui';

interface Props {
  list: ProjectList;
  section: SettingsSection;
  onSection: (section: SettingsSection) => void;
  onClose: () => void;
}

export function SettingsDialog({ list, section, onSection, onClose }: Props) {
  const { t } = useI18n();
  const row = useTabRow(section);
  return (
    <Dialog title={t('settings.title')} size="large" onClose={onClose}>
      <div ref={row} className="tabs" role="tablist" aria-label={t('settings.title')} onKeyDown={onTabKeys} onClickCapture={useBrings(section)}>
        {SECTIONS.map((name) => (
          <button
            key={name}
            type="button"
            role="tab"
            tabIndex={section === name ? 0 : -1}
            aria-selected={section === name}
            onClick={() => onSection(name)}
          >
            {t(settingsLabel(name))}
          </button>
        ))}
      </div>
      <div role="tabpanel" aria-label={t(settingsLabel(section))} className="settings">
        {section === 'general' && <General />}
        {section === 'models' && <AiServices />}
        {section === 'usage' && <UsageSettings />}
        {section === 'signing' && <SigningSettings />}
        {section === 'skills' && <SkillsSettings />}
        {section === 'mcp' && <McpSettings />}
        {section === 'board' && <TalkSourceSettings />}
        {section === 'permissions' && <Permissions list={list} />}
        {section === 'feedback' && <Feedback />}
        {section === 'about' && <About />}
      </div>
    </Dialog>
  );
}

function General() {
  const { t, language } = useI18n();
  const { settings, saveSettings } = useShell();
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
      <LampSetting />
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
      <div className="field">
        <label className="check">
          <input
            type="checkbox"
            checked={settings.online_pictures}
            onChange={(event) => saveSettings({ online_pictures: event.target.checked })}
          />
          {t('settings.online_pictures')}
        </label>
        <span className="field__hint">{t('settings.online_pictures_hint')}</span>
      </div>
      <DesktopSettings />
      <LeakSettings />
      <ShellSetting />
      <QueueSettings />
      <UpdateSettings />
      <TakeoverSetting />
      <Folders />
      <GuideSettings />
      <div className="callout">
        <p>{t(SERVICE_HINT)}</p>
        <Button icon={Power} onClick={quit}>
          {t('settings.quit')}
        </Button>
      </div>
    </>
  );
}
