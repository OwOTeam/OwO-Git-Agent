import { Power } from 'lucide-react';
import { useLayoutEffect, useRef, type ReactNode } from 'react';
import type { InterfaceId, Language, Motion, Theme } from '../../api/types';
import { LANGUAGES, useI18n } from '../../i18n';
import { SERVICE_HINT, useQuit } from '../../logic/models';
import { SECTIONS, settingsLabel, useShell } from '../../logic/shell';
import { onTabKeys } from '../../lib/tabKeys';
import { About } from '../../features/about/About';
import { Feedback } from '../../features/Feedback';
import { useBrings } from '../../parts/useBrings';
import { useMoreBelow } from '../../parts/useMore';
import { useTabRow } from '../../parts/useTabRow';
import { Permissions, type ProjectList } from '../../features/Permissions';
import { SigningSettings } from '../../features/SigningSettings';
import { TalkSourceSettings } from '../../features/board/TalkSources';
import { DesktopSettings } from '../../features/DesktopSettings';
import { GlassSetting } from './GlassSetting';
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
import { Btn, Seg } from '../kit';

/** More sections than fit side by side on a phone, so they are one row that scrolls. */
export function SettingsTabs() {
  const { t } = useI18n();
  const { section, openSettings } = useShell();
  const chosen = section ?? 'general';
  const row = useTabRow(chosen);
  return (
    <div ref={row} className="tabline" role="tablist" aria-label={t('settings.title')} onKeyDown={onTabKeys} onClickCapture={useBrings(chosen)}>
      {SECTIONS.map((id) => (
        <button
          key={id}
          type="button"
          role="tab"
          aria-selected={id === chosen}
          aria-controls="settings-panel"
          tabIndex={id === chosen ? 0 : -1}
          onClick={() => openSettings(id)}
        >
          {t(settingsLabel(id))}
        </button>
      ))}
    </div>
  );
}

export function SettingsPanel({ list }: { list: ProjectList }) {
  const { t } = useI18n();
  const { section: selected, settingsTarget } = useShell();
  const section = selected ?? 'general';
  const panel = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLElement | null>(null);
  useLayoutEffect(() => {
    body.current = panel.current?.parentElement ?? null;
    if (selected && !settingsTarget) body.current?.scrollTo(0, 0);
  }, [selected, settingsTarget]);
  useMoreBelow(body, selected, panel);
  return (
    <div ref={panel} id="settings-panel" role="tabpanel" aria-label={t(settingsLabel(section))} className="stack">
      {selected === 'general' && <General />}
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
  const { settings, saveSettings } = useShell();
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
        <GlassSetting />
        <LampSetting />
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
        <Row label={t('settings.online_pictures')} hint={t('settings.online_pictures_hint')}>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            aria-label={t('settings.online_pictures')}
            checked={settings.online_pictures}
            onChange={(event) => saveSettings({ online_pictures: event.target.checked })}
          />
        </Row>
      </div>
      <DesktopSettings />
      <LeakSettings />
      <ShellSetting />
      <QueueSettings />
      <SettingsTarget label={t('update.title')} from={(opener) => opener?.textContent === t('update.look')}>
        <UpdateSettings />
      </SettingsTarget>
      <GuideSettings />
      <div className="card">
        <TakeoverSetting />
        <Folders />
        <Row label={t('settings.service')} hint={t(SERVICE_HINT)}>
          <Btn icon={Power} onClick={quit}>{t('settings.quit')}</Btn>
        </Row>
      </div>
    </>
  );
}
