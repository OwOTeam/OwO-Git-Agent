import { useEffect } from 'react';
import { api, toApiError } from '../api/client';
import { useI18n } from '../i18n';
import { askLater, ENOUGH, isTimeToAsk, neverAsk, onDeed } from '../lib/deeds';
import { useResource } from '../lib/useResource';
import { isCovered } from '../lib/windows';
import { useGuide } from './guide';
import { useAction, useShell } from './shell';
import { useTools } from './tools';

/** `null` without a sign-in. */
interface Known {
  starred: boolean | null;
}
const read = () => api.get<Known>('/github/star');

/** Then only the page of GitHub helps. */
const ELSEWHERE = ['github_signed_out', 'github_token_rejected', 'github_refused'] as const;
export type StarProblem = (typeof ELSEWHERE)[number];
const elsewhere = (error: unknown) => ELSEWHERE.find((code) => code === toApiError(error).code);

/** A star for this program: with one click for whoever is signed in, and on the page of GitHub for the others. */
function useGiving() {
  const { t } = useI18n();
  const { notify } = useShell();
  const { open } = useTools();
  const { busy, run } = useAction();
  return {
    busy: busy !== null,
    give: (on: boolean, done: () => unknown, byItself = false) =>
      run('star', async () => {
        try {
          await (on ? api.put('/github/star', undefined) : api.remove('/github/star'));
        } catch (error) {
          const problem = elsewhere(error);
          // Taking it back is not a reason to ask for one.
          if (!problem || !on) throw error;
          return open({ kind: 'star', problem, byItself });
        }
        neverAsk();
        await done();
        notify(on ? { tone: 'ok', title: t('star.thanks') } : { tone: 'info', title: t('star.taken_back') });
      }),
  };
}

/** The button that is always there. */
export function useStar() {
  const { busy, give } = useGiving();
  const known = useResource('star', read);
  const starred = known.data?.starred === true;
  // Twice in a row would take it back again.
  return { starred, busy, change: () => void (busy || give(!starred, known.reload)) };
}

/** The window. Closing it without an answer only puts the question off. */
export function useStarWindow(byItself: boolean) {
  const { close } = useTools();
  const { openSettings } = useShell();
  const { busy, give } = useGiving();
  const answer = () => {
    neverAsk();
    close();
  };
  return {
    busy,
    give: () => give(true, close, byItself),
    /** Whoever goes there has understood the question. */
    leaves: neverAsk,
    answer,
    signIn: () => {
      close();
      openSettings('signing');
    },
    close: () => {
      if (byItself) askLater();
      close();
    },
  };
}

/** Somebody writes, and a window would take the keyboard away. */
function isWriting() {
  const at = document.activeElement;
  // The editor for code is in a root of its own.
  return !!at && (at.shadowRoot !== null || at.matches('textarea, [contenteditable], input:not([type=checkbox], [type=radio])'));
}
const isFree = () => isTimeToAsk() && !isCovered() && !isWriting();

/** Asks for a star once the program was of use. Never whoever has given one. */
export function StarPrompt() {
  const { open } = useTools();
  const { page } = useGuide();
  useEffect(() => {
    if (page !== null) return;
    let timer = 0;
    let isLooking = false;
    const stop = () => {
      clearInterval(timer);
      timer = 0;
    };
    const look = async () => {
      if (!isTimeToAsk()) return stop();
      if (isLooking || !isFree()) return;
      isLooking = true;
      let problem: StarProblem | null = null;
      try {
        // Only now: until the window was free, somebody may have signed in or given one.
        const { starred } = await read();
        if (starred) return neverAsk();
        if (starred === null) problem = 'github_signed_out';
      } catch (error) {
        problem = elsewhere(error) ?? null;
        // Nobody knows without the internet whether there is a star already.
        if (!problem) return askLater(ENOUGH);
      } finally {
        isLooking = false;
      }
      if (!timer || !isFree()) return;
      // Put off before it is there: another window, or this one after it was loaded again, must not ask as well.
      askLater();
      open({ kind: 'star', problem, byItself: true });
    };
    const forget = onDeed(() => {
      if (!timer && isTimeToAsk()) timer = window.setInterval(() => void look(), 400);
    });
    return () => {
      stop();
      forget();
    };
  }, [page, open]);
  return null;
}
