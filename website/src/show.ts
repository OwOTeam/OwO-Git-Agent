import { shot } from './shots';
import { isCalm, plain, t, the } from './texts';

/** What the program looks like. The first one shows the desks in both ways. */
const PICTURES: { name: string; files: string[] }[] = [
  { name: 'desks', files: ['solid', 'flat'] },
  { name: 'plan', files: ['compare'] },
  ...['conflict', 'board', 'task', 'share', 'secrets', 'tokens', 'usage', 'quota', 'storage', 'people', 'packages'].map((name) => ({ name, files: [name] })),
];
const PACE = 4200;
const icon = (path: string) => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${path}"/></svg>`;

/** Goes on by itself while nobody points at it, and stops for good when the visitor says so. */
export function show() {
  const box = the('#show');
  let at = 0, timer = 0, isHere = false, isHeld = false, isStopped = isCalm;
  box.style.setProperty('--pace', `${PACE}ms`);
  box.innerHTML = `<div class="view">${PICTURES.map(({ name, files }) => `<figure class="${files.length > 1 ? 'both' : ''}">${files.map((f, i) => `<span><img data-shot="${f}" alt="${i ? '' : plain(t(`shot.${name}_alt`))}" width="1360" height="860" decoding="async"></span>`).join('')}</figure>`).join('')}</div>
    <div class="words"><button class="round" data-by="-1" aria-label="${t('now.before')}">${icon('m15 5-7 7 7 7')}</button><p></p><div class="row"><button class="round" data-by="1" aria-label="${t('now.after')}">${icon('m9 5 7 7-7 7')}</button><button class="round" id="hold"></button></div>
    <div class="strip">${PICTURES.map(({ name }, i) => `<button data-to="${i}" aria-label="${plain(t('now.show', { name: t(`shot.${name}`) }))}"><i></i></button>`).join('')}</div></div>`;
  const figures = [...box.querySelectorAll('figure')], strip = [...box.querySelectorAll<HTMLElement>('.strip button')], words = the('.words p', box), hold = the('#hold', box);

  /** Only this picture and the next one are fetched. */
  function load(index: number) { for (const img of figures[index % figures.length].querySelectorAll('img')) { const file = shot(img.dataset.shot!); if (img.getAttribute('src') !== file) img.src = file; } }
  function run() {
    clearTimeout(timer);
    const goes = isHere && !isHeld && !isStopped;
    box.classList.toggle('paused', !goes);
    if (goes) timer = window.setTimeout(() => turn(at + 1), PACE);
  }
  function turn(to: number) {
    const next = (to + figures.length) % figures.length, { name } = PICTURES[next];
    load(next); load(next + 1);
    figures.forEach((f, i) => { f.classList.toggle('gone', i === at && i !== next); f.classList.toggle('on', i === next); });
    at = next;
    words.innerHTML = `<b>${plain(t(`shot.${name}`))}</b><span>${plain(t(`shot.${name}_text`))}</span>`;
    strip.forEach((b, i) => { b.classList.toggle('seen', i < at); b.removeAttribute('aria-current'); void b.offsetWidth; if (i === at) b.setAttribute('aria-current', 'true'); });
    run();
  }
  function stop(isNow: boolean) { isStopped = isNow; hold.innerHTML = icon(isNow ? 'M8 5v14l11-7Z' : 'M8 5v14M16 5v14'); hold.setAttribute('aria-label', t(isNow ? 'now.play' : 'now.pause')); run(); }

  box.addEventListener('click', (e) => {
    const b = (e.target as Element).closest<HTMLElement>('button');
    if (!b) return;
    if (b === hold) { stop(!isStopped); if (!isStopped) turn(at + 1); return; }
    turn(b.dataset.to ? Number(b.dataset.to) : at + Number(b.dataset.by));
  });
  // The bar starts again with the time, so that both say the same.
  const wait = (isNow: boolean) => { if (isHeld === isNow) return; isHeld = isNow; if (isNow) run(); else turn(at); };
  the('.view', box).addEventListener('pointerenter', (e) => { if (e.pointerType === 'mouse') wait(true); });
  the('.view', box).addEventListener('pointerleave', () => wait(false));
  box.addEventListener('focusin', (e) => { if ((e.target as Element).matches(':focus-visible')) wait(true); });
  box.addEventListener('focusout', () => wait(false));
  stop(isStopped);
  return { seen(isNow: boolean) { isHere = isNow; if (isNow) turn(at); else run(); }, dress() { if (isHere) { load(at); load(at + 1); } } };
}
