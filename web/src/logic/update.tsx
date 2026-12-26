import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import { api } from '../api/client';
import type { Update } from '../api/types';
import { useI18n } from '../i18n';
import { desktop } from '../lib/desktop';
import { rememberVersion, wasOlder } from '../lib/lastVersion';
import { hasUnsavedText } from '../lib/unsaved';
import { sameContent, useResource } from '../lib/useResource';
import { version } from '../lib/version';
import { useAction, useShell } from './shell';

/** The service asks GitHub once a day. This only asks the service. */
const RARELY = 300_000;
const OFTEN = 500;
/** The service forgets after 90 seconds that there is text (`TYPED` in `update.rs`). */
const REMINDS = 20_000;
/** After an update the new version starts once to try it, and then to stay. */
const STEADY = 6;
const RELOADED = 'owo-reloaded';

/** Whether this page belongs to the version that was replaced. It loads itself again only once, in case that both never agree. */
const isOutdated = (now: string) => now !== version && sessionStorage.getItem(RELOADED) !== now;

interface Value {
  update: Update | undefined;
  /** The newer version, if there is one that the user should know of. */
  fresh: string | null;
  /** The version that has just taken the place of an older one, until somebody has seen it. */
  updated: string | null;
  closeUpdated: () => void;
  busy: string | null;
  check: () => void;
  install: () => void;
  cancel: () => void;
}

const Context = createContext<Value | null>(null);

export function useUpdate(): Value {
  const value = useContext(Context);
  if (!value) throw new Error('UpdateProvider is missing');
  return value;
}

export function UpdateProvider({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  const { confirm } = useShell();
  const { busy, run } = useAction();
  const { data: update, reload } = useResource('update', () => api.get<Update>('/update'), 0, sameContent);
  const active = Boolean(update?.progress);
  useEffect(() => {
    // Also while the window is hidden, unlike other lists.
    const timer = setInterval(() => void reload(), active ? OFTEN : RARELY);
    return () => clearInterval(timer);
  }, [active, reload]);
  useEffect(() => {
    if (!desktop) return;
    // Every request says whether there is text. This makes sure that there is one.
    const timer = setInterval(() => hasUnsavedText() && void reload(), REMINDS);
    return () => clearInterval(timer);
  }, [reload]);
  // Also after an installation by hand, which the service does not know of.
  const [updated, setUpdated] = useState(() => (wasOlder(version) ? version : null));
  useEffect(() => {
    // Not before somebody has closed the window about it: a page in the tray is seen by nobody.
    if (update && !updated && !isOutdated(update.version)) rememberVersion(version);
  }, [update, updated]);
  const closed = useRef<string | null>(null);
  const sawResult = useCallback(() => void api.post('/update/seen').then(reload, () => undefined), [reload]);
  // The service can answer only after the window was closed.
  const tellUpdated = useCallback((now: string) => (closed.current === now ? sawResult() : setUpdated(now)), [sawResult]);
  useNews(update, reload, tellUpdated);
  useNewPage(update);

  const closeUpdated = () => {
    closed.current = updated;
    setUpdated(null);
    if (update?.result && !update.result.seen) sawResult();
  };
  const found = update?.found;
  const act = (name: string, work: () => Promise<unknown>) => void run(name, work).finally(reload);
  const install = async () => {
    if (!found) return;
    const unsaved = hasUnsavedText();
    const agreed = await confirm({
      title: t('update.install_title', { version: found.version }),
      lines: [t('update.install_text'), ...(unsaved ? [t('update.install_unsaved')] : [])],
      confirm: t('update.install'),
      easy: !unsaved,
    });
    if (agreed) act('install', () => api.post('/update/install'));
  };
  const value: Value = {
    update,
    fresh: found?.version ?? null,
    updated,
    closeUpdated,
    busy,
    check: () => act('check', () => api.post('/update/check')),
    install: () => void install(),
    cancel: () => act('cancel', () => api.remove('/update/install')),
  };
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

/** Says once that there is a new version, and once how installing it went. */
function useNews(update: Update | undefined, reload: () => Promise<void>, onUpdated: (version: string) => void) {
  const { t } = useI18n();
  const { settings, notify, openSettings } = useShell();
  const { updates } = settings;
  const said = useRef('');
  useEffect(() => {
    if (!update || update.progress || isOutdated(update.version)) return;
    const { found, result } = update;
    const over = result && !result.seen ? result : null;
    // What installs itself is only worth a word afterwards.
    const waits = updates === 'auto' && update.can_install;
    const fresh = found && !update.told && !waits && updates !== 'never' ? found : null;
    // Until the service knows that it was said, it gives the same answer.
    const news = [over?.version, fresh?.version].join(' ');
    if ((!over && !fresh) || said.current === news) return;
    said.current = news;
    if (over?.succeeded) onUpdated(over.version);
    else if (over) notify({ tone: 'problem', title: t('update.back', { version: over.version }) });
    if (fresh) {
      notify({
        tone: 'attention',
        title: t('update.found', { version: fresh.version }),
        action: { label: t('update.look'), run: () => openSettings('general') },
      });
    }
    // The window about it says so when it is closed.
    if (over?.succeeded) return;
    void api
      .post('/update/seen')
      .then(reload)
      .catch(() => (said.current = ''));
  }, [update, updates, notify, openSettings, reload, onUpdated, t]);
}

/** Goes on with the page of the new version, once that is here to stay. */
function useNewPage(update: Update | undefined) {
  const { t } = useI18n();
  const { notify } = useShell();
  const now = update?.version;
  useEffect(() => {
    if (!now || !isOutdated(now)) return;
    let left = false;
    void (async () => {
      for (let good = 0; good < STEADY; ) {
        await new Promise((resolve) => setTimeout(resolve, OFTEN));
        good = await api.get('/health').then(
          () => good + 1,
          () => 0,
        );
        if (left) return;
      }
      sessionStorage.setItem(RELOADED, now);
      if (!hasUnsavedText()) return location.reload();
      notify({
        tone: 'attention',
        title: t('update.stale', { version: now }),
        action: { label: t('update.stale_button'), run: () => location.reload() },
        stays: true,
      });
    })();
    return () => {
      left = true;
    };
  }, [now, notify, t]);
}
