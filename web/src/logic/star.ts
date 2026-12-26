import { useEffect } from 'react';
import { api, toApiError } from '../api/client';
import type { Thanks } from '../api/star';
import { useI18n } from '../i18n';
import { askLater, ENOUGH, isTimeToAsk, neverAsk, onDeed } from '../lib/deeds';
import type { Spot } from '../lib/thanks';
import { useResource } from '../lib/useResource';
import { isCovered } from '../lib/windows';
import { isWriting } from '../lib/writing';
import { useGuide } from './guide';
import { useAction, useShell } from './shell';
import { useThanks } from './thanks';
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

/**
 * A star for this program: with one click for whoever is signed in, and on the
 * page of GitHub for the others. The owl says thank you for the first one.
 */
function useGiving() {
  const { t } = useI18n();
  const { notify } = useShell();
  const { open } = useTools();
  const { thank, reload } = useThanks();
  const { busy, run } = useAction();
  return {
    busy: busy !== null,
    /** `from` is where the star on the button is. */
    give: (from: Spot, done: () => unknown, byItself = false) =>
      run('star', async () => {
        let thanks: Thanks;
        try {
          thanks = await api.put<Thanks>('/github/star', undefined);
        } catch (error) {
          const problem = elsewhere(error);
          if (!problem) throw error;
          return open({ kind: 'star', problem, byItself });
        }
        neverAsk();
        await done();
        void reload();
        if (thanks.first) thank(from, thanks.number);
        else notify({ tone: 'ok', title: t('star.thanks') });
      }),
    takeBack: (done: () => unknown) =>
      run('star', async () => {
        await api.remove('/github/star');
        neverAsk();
        await done();
        void reload();
        notify({ tone: 'info', title: t('star.taken_back') });
      }),
    /** Given on the page of GitHub. Only the user can say so. */
    given: (from: Spot) =>
      run('star', async () => {
        const { first } = await api.post<Thanks>('/keepsake');
        void reload();
        if (first) thank(from, null);
      }),
  };
}

/** The button that is always there. */
export function useStar() {
  const { busy, give, takeBack } = useGiving();
  const known = useResource('star', read);
  const starred = known.data?.starred === true;
  return { starred, busy, change: (from: Spot) => void (starred ? takeBack(known.reload) : give(from, known.reload)) };
}

/** The window. Closing it without an answer only puts the question off. */
export function useStarWindow(byItself: boolean) {
  const { close } = useTools();
  const { openSettings } = useShell();
  const { busy, give, given } = useGiving();
  const answer = () => {
    neverAsk();
    close();
  };
  return {
    busy,
    give: (from: Spot) => give(from, close, byItself),
    /** Whoever goes there has understood the question. */
    leaves: neverAsk,
    answer,
    have: (from: Spot) => {
      answer();
      void given(from);
    },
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
