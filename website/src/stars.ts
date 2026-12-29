import type { Stage } from './scene/stage';
import { milestoneOf, nextOf, sizeOf, toCelebrate, type Milestone } from './milestones.mjs';
import { isCalm, t, the } from './texts';

const REPOSITORY = 'https://api.github.com/repos/OwOTeam/OwO-Git-Agent';
const language = document.documentElement.lang;

/** Asked once for each visit. Whatever goes wrong, the number from the build stays. */
async function ask(): Promise<number | undefined> {
  try {
    const answer = await fetch(REPOSITORY, { headers: { accept: 'application/vnd.github+json' }, credentials: 'omit', referrerPolicy: 'no-referrer', signal: AbortSignal.timeout(6000) });
    const stars = answer.ok ? (await answer.json() as { stargazers_count?: unknown }).stargazers_count : undefined;
    return Number.isInteger(stars) && Number(stars) >= 0 ? Number(stars) : undefined;
  } catch { return undefined; }
}

/** The star beside the owl: gold for whoever comes near, a surprise for whoever clicks, fireworks for round numbers. */
export function stars(getStage: () => Stage | undefined, sky: { hold(sky: 'night' | null): void }) {
  const plate = the<HTMLAnchorElement>('#star'), wish = the<HTMLDialogElement>('#wish'), cheer = the('#cheer'), root = document.documentElement;
  const built = JSON.parse(plate.dataset.built!) as { stars: number; milestone: Milestone };
  let count = built.stars, ending = 0, hasDanced = false;

  function write() {
    the('b', plate).innerHTML = `<i>★</i> ${count ? new Intl.NumberFormat(language, { notation: 'compact', maximumFractionDigits: 1 }).format(count) : 'GitHub'}`;
    if (count) plate.setAttribute('aria-label', t('star.label', { count: String(count) }));
    the('#wish-count').textContent = t('star.yours', { count: String(count + 1) });
    the('#wish-next').textContent = t('star.next', { count: String(nextOf(count) - count) });
  }

  function open() {
    getStage()?.sprinkle();
    write();
    // Golden stars rain through the window. They are only decoration, and gone after some seconds.
    the('#wish-rain').innerHTML = isCalm ? '' : Array.from({ length: 34 }, () => `<i style="--x:${(Math.random() * 100).toFixed(1)}%;--d:${(Math.random() * 1.6).toFixed(2)}s;--t:${(1.9 + Math.random() * 1.8).toFixed(2)}s;--s:${(0.5 + Math.random()).toFixed(2)};--r:${Math.round(Math.random() * 720 - 360)}deg">★</i>`).join('');
    wish.showModal();
  }

  function finish() {
    clearTimeout(ending);
    if (!root.classList.contains('party')) return;
    root.classList.remove('party'); cheer.hidden = true;
    getStage()?.endShow(); sky.hold(null);
  }
  /** It gets dark, the title steps aside, and the number appears in the sky. */
  function celebrate(size: 1 | 2 | 3, number?: number, words = 'star.small') {
    const stage = getStage();
    if (!stage || root.classList.contains('party')) return;
    cheer.textContent = number ? t('star.reached', { count: new Intl.NumberFormat(language).format(number) }) : t(words);
    cheer.hidden = false;
    if (isCalm) { ending = window.setTimeout(() => { cheer.hidden = true; }, 9000); return; }
    sky.hold('night'); root.classList.add('party');
    hasDanced = true;
    ending = window.setTimeout(finish, stage.celebrate(size, number) * 1000 + 700);
  }

  plate.addEventListener('click', (e) => { if (e.ctrlKey || e.metaKey || e.shiftKey) return; e.preventDefault(); e.stopPropagation(); open(); });
  plate.addEventListener('focus', () => { if (plate.matches(':focus-visible')) getStage()?.want(true); });
  plate.addEventListener('blur', () => getStage()?.want(false));
  wish.addEventListener('click', (e) => { if (e.target === wish || (e.target as Element).closest('[data-close]')) wish.close(); });
  the('#wish-show').addEventListener('click', () => { wish.close(); celebrate(1); });
  addEventListener('keydown', (e) => { if (e.key === 'Escape') finish(); });
  write();

  return {
    open,
    finish,
    /** `isFirst` says whether the visitor is looking at the office. */
    async visit(isFirst: () => boolean) {
      // Now and then somebody in the office just feels like dancing. Once for each visit, and only while it is watched.
      if (!isCalm) setInterval(() => { if (!hasDanced && isFirst() && !document.querySelector('dialog[open]') && Math.random() < 0.3) celebrate(1, undefined, 'star.break'); }, 25_000);
      const now = await ask();
      if (now !== undefined) { count = now; write(); }
      const wanted = import.meta.env.DEV ? Number(new URLSearchParams(location.search).get('party')) : 0;
      let seen: number | null = null;
      try { const kept = localStorage.getItem('milestone'); seen = kept === null ? null : Number(kept); } catch { /* Then as if for the first time. */ }
      const reached = wanted || toCelebrate(count, built.milestone, Number.isFinite(seen) ? seen : null, new Date());
      const keep = () => { try { localStorage.setItem('milestone', String(Math.max(seen ?? 0, reached, milestoneOf(count)))); } catch { /* It may come again. */ } };
      if (!reached) { keep(); return; }
      // Nobody is pulled away from what they read. It then waits for the next visit.
      if (!isFirst()) return;
      keep();
      setTimeout(() => { if (isFirst()) celebrate(sizeOf(reached), reached); }, 1200);
    },
  };
}
