import { facts, isCalm, segments, t, the } from '../texts';
import { graph, type Operation } from './graph';

type Step = 'now' | 'busy' | 'tried' | 'stale' | 'clash' | 'done';
const fact = (key: string, isWarning = false) => ({ text: t(`fact.${key}`), more: t(`fact.${key}_text`), isWarning });
const FACTS = {
  merge: () => [fact('conflict', true), fact('files'), fact('backup')],
  rebase: () => [fact('renamed', true), fact('conflict', true), fact('backup')],
  push: () => [fact('public', true), fact('secrets'), fact('safe')],
};
const button = (act: string, text: string, isMain = false) => `<button class="btn${isMain ? ' act' : ''}" data-do="${act}">${text}</button>`;

/** Merge, rebase or push in an invented shop: first in a copy, then for real. */
export function rehearse() {
  const all: Operation[] = ['merge', 'rebase', 'push'], side = the('#side'), badge = the('#state'), picture = the('#graph');
  let operation: Operation = 'merge', step: Step = 'now', wasStale = false;

  function show(to: Step) {
    step = to;
    const verb = t(`op.${operation}.verb`), name = t(`op.${operation}`), isPush = operation === 'push';
    badge.className = `badge ${step}`; badge.textContent = t(`state.${step}`);
    const pick = (branch: string, commit: string, price: number) => `<button data-do="pick"><code>const free = ${price};</code><small>${t('side.from', { branch, commit })}</small></button>`;
    side.innerHTML = {
      now: () => `<h3>${name}</h3><p>${t('side.now')}</p><div class="row">${button('try', t('do.try'), true)}</div>`,
      busy: () => `<h3>${name}</h3><p>${t('side.busy')}</p>`,
      tried: () => `<h3>${t('side.tried', { verb })}</h3>${facts(FACTS[operation]())}<div class="row">${button('agree', t('do.agree', { verb }), true)}${button('back', t('do.cancel'))}${wasStale ? '' : button('stale', t('do.stale'))}</div>`,
      stale: () => `<h3>${t('side.stale')}</h3><p>${t('side.stale_text')}</p><div class="row">${button('try', t('do.again'), true)}</div>`,
      clash: () => `<h3>${t('side.clash')}</h3><p>${t('side.clash_text')}</p><div class="pick">${pick('main', t('commit.fix'), 99)}${pick('feature/cart', t('commit.free'), 79)}</div>`,
      done: () => `<h3>${t('side.done', { verb })}</h3><p>${t(isPush ? 'side.pushed_text' : 'side.done_text')}</p><div class="row">${button('back', t(isPush ? 'do.repeat' : 'do.undo'))}</div>`,
    }[step]();
    picture.innerHTML = graph(operation, step === 'done' ? 'done' : step === 'tried' || step === 'clash' ? 'after' : 'now');
    picture.setAttribute('aria-label', `${name}: ${badge.textContent}`);
  }

  side.addEventListener('click', (e) => {
    const act = (e.target as Element).closest<HTMLElement>('[data-do]')?.dataset.do;
    if (!act) return;
    if (act === 'try') { const mine = operation; show('busy'); setTimeout(() => { if (step === 'busy' && operation === mine) show('tried'); }, isCalm ? 0 : 750); }
    if (act === 'back') { wasStale = false; show('now'); }
    if (act === 'stale') { wasStale = true; show('stale'); }
    if (act === 'agree') show(operation === 'push' ? 'done' : 'clash');
    if (act === 'pick') show('done');
    side.querySelector('button')?.focus({ preventScroll: true });
  });
  segments(the('#ops'), all.map((o) => t(`op.${o}`)), (i) => { operation = all[i]; wasStale = false; show('now'); });
  show('now');
}
