import { Download, RefreshCw, X } from 'lucide-react';
import { ApiError, api } from '../api/client';
import type { Autostart, NewVersion, Update, UpdateProgress } from '../api/types';
import { useI18n } from '../i18n';
import { inLanguage } from '../lib/changelog';
import { useResource } from '../lib/useResource';
import { FULL_VERSION, version } from '../lib/version';
import { useAction, useShell } from '../logic/shell';
import { useUpdate } from '../logic/update';
import { useKit } from '../parts/kit';
import { OutLink } from '../parts/OutLink';
import { Tick } from '../parts/Tick';
import { Notes } from './Notes';

/** How the program starts, and how it gets newer. */
export function UpdateSettings() {
  const { t, ago } = useI18n();
  const { settings, saveSettings } = useShell();
  const { Button, Card, Choice } = useKit();
  const { updates } = settings;
  const { update, busy, check } = useUpdate();
  if (!update) return null;
  const { found, progress, checked_at: checked } = update;
  const state = found
    ? t('update.found', { version: found.version })
    : checked
      ? t('update.current', { ago: ago(checked) })
      : t('update.never_checked');
  return (
    <Card title={t('update.title')}>
      <Choice label={t('update.version', { version: update.version === version ? FULL_VERSION : update.version })} hint={<span role="status">{state}</span>}>
        <Button icon={RefreshCw} busy={busy === 'check'} disabled={Boolean(progress)} onClick={check}>
          {t('update.check')}
        </Button>
      </Choice>
      {found && <Found found={found} update={update} />}
      <Choice label={t('update.looks')} hint={t(updates === 'never' ? 'update.looks_off' : 'update.looks_hint')}>
        <input
          type="checkbox"
          role="switch"
          className="switch"
          aria-label={t('update.looks')}
          checked={updates !== 'never'}
          onChange={({ target }) => void saveSettings({ updates: target.checked ? 'ask' : 'never' })}
        />
      </Choice>
      {/* Turning it on also turns on looking for new versions. */}
      <Choice label={t('update.installs')} hint={t(update.replaces_itself ? 'update.installs_hint' : 'update.by_hand')}>
        <Tick
          type="checkbox"
          role="switch"
          className="switch"
          aria-label={t('update.installs')}
          disabled={!update.replaces_itself}
          checked={updates === 'auto' && update.replaces_itself}
          onChange={({ target }) => void saveSettings({ updates: target.checked ? 'auto' : 'ask' })}
        />
      </Choice>
      <StartsAlone />
    </Card>
  );
}

function Found({ found, update }: { found: NewVersion; update: Update }) {
  const { t, language } = useI18n();
  const { Button, Disclose, Problem, names } = useKit();
  const { busy, install } = useUpdate();
  const { problem, progress } = update;
  const notes = inLanguage(found.notes, language);
  return (
    <div className="update-found">
      {problem && !progress && <Problem error={new ApiError(problem.code, problem.detail)} />}
      {progress ? (
        <Progress progress={progress} version={found.version} />
      ) : update.can_install ? (
        <div className={names.row}>
          <Button kind="primary" icon={Download} busy={busy === 'install'} onClick={install}>
            {t('update.install')}
          </Button>
        </div>
      ) : (
        <>
          <p className={names.muted}>{t('update.by_hand')}</p>
          <div>
            <OutLink href={found.page}>{t('update.page')}</OutLink>
          </div>
        </>
      )}
      {/* After the button, because it can be long. */}
      {notes && (
        <Disclose summary={t('update.notes')} open>
          <Notes text={notes} />
        </Disclose>
      )}
    </div>
  );
}

function Progress({ progress, version }: { progress: UpdateProgress; version: string }) {
  const { t, size } = useI18n();
  const { Button, names } = useKit();
  const { busy, cancel } = useUpdate();
  if (progress.stage === 'restarting') return null;
  const loading = progress.stage === 'downloading';
  const share = loading && progress.total ? Math.min(progress.received / progress.total, 1) : 1;
  return (
    <>
      <p>{loading ? t('update.downloading', { version }) : t('update.waiting')}</p>
      {loading ? (
        <>
          <progress className="update-bar" value={share} aria-label={t('update.downloading', { version })} />
          <p className={names.muted}>
            {size(progress.received)} / {size(progress.total)}
          </p>
        </>
      ) : (
        <ul className="update-reasons">
          {progress.reasons.map((reason) => (
            <li key={reason}>{t(`update.waits_${reason}`)}</li>
          ))}
        </ul>
      )}
      <div className={names.row}>
        <Button icon={X} busy={busy === 'cancel'} onClick={cancel}>
          {t('update.cancel')}
        </Button>
      </div>
    </>
  );
}

function StartsAlone() {
  const { t } = useI18n();
  const { Choice } = useKit();
  const { busy, run } = useAction();
  const { data, reload } = useResource('autostart', () => api.get<Autostart>('/autostart'));
  if (!data?.available) return null;
  return (
    <Choice label={t('update.autostart')} hint={t('update.autostart_hint')}>
      <Tick
        type="checkbox"
        role="switch"
        className="switch"
        aria-label={t('update.autostart')}
        checked={data.on}
        busy={busy !== null}
        onChange={({ target }) => void run('autostart', () => api.put('/autostart', { on: target.checked }).finally(reload))}
      />
    </Choice>
  );
}

