import { Power } from 'lucide-react';
import { useLayoutEffect, useRef } from 'react';
import { useKit } from '../../parts/kit';
import type { InterfaceId, Language, Motion, Theme } from '../../api/types';
import { LANGUAGES, useI18n } from '../../i18n';
import { onTabKeys } from '../../lib/tabKeys';
import { SERVICE_HINT, useQuit } from '../../logic/models';
import { SECTIONS, settingsLabel, useShell, type SettingsSection } from '../../logic/shell';
import { About } from '../../features/about/About';
import { Feedback } from '../../features/Feedback';
import { useBrings } from '../../parts/useBrings';
import { useMoreBelow } from '../../parts/useMore';
import { useTabRow } from '../../parts/useTabRow';
import { Permissions, type ProjectList } from '../../features/Permissions';
import { SigningSettings } from '../../features/SigningSettings';
import { TalkSourceSettings } from '../../features/board/TalkSources';
import { DesktopSettings } from '../../features/DesktopSettings';
import { LampSetting } from '../../features/lamps/LampSetting';
import { LeakSettings } from '../../features/leaks/LeakSettings';
import { McpSettings } from '../../features/mcp/McpSettings';
import { Folders } from '../../features/Folders';
import { SettingsTarget } from '../../features/guide/SettingsTarget';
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
  const body = useRef<HTMLDivElement>(null);
  const { settingsTarget } = useShell();
  useLayoutEffect(() => {
    if (!settingsTarget) body.current?.scrollTo(0, 0);
  }, [section, settingsTarget]);
  useMoreBelow(body, section);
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
      <div ref={body} role="tabpanel" aria-label={t(settingsLabel(section))} className="settings">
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
  const { Choice, Views } = useKit();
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
      <Choice label={t('settings.motion')} hint={t('settings.motion_hint')}>
        <Views label={t('settings.motion')} value={settings.motion} options={[
          { id: 'system', label: t('settings.theme_system') },
          { id: 'on', label: t('settings.motion_on') },
          { id: 'off', label: t('settings.motion_off') },
        ]} onChange={(motion) => void saveSettings({ motion: motion as Motion })} />
      </Choice>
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
      {(['confirm_changes', 'online_pictures'] as const).map((key) => (
        <Choice key={key} label={t(`settings.${key}`)} hint={t(`settings.${key}_hint`)}>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            aria-label={t(`settings.${key}`)}
            checked={settings[key]}
            onChange={(event) => void saveSettings({ [key]: event.target.checked })}
          />
        </Choice>
      ))}
      <DesktopSettings />
      <LeakSettings />
      <ShellSetting />
      <QueueSettings />
      <SettingsTarget label={t('update.title')} from={(opener) => opener?.textContent === t('update.look')}>
        <UpdateSettings />
      </SettingsTarget>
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
