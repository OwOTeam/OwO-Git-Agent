import { FLIGHT } from './scene/shots';
import { isCalm, the } from './texts';

const root = document.documentElement;
export const slides = [...document.querySelectorAll<HTMLElement>('.slide')];
const TURNS: Record<string, number> = { ArrowDown: 1, PageDown: 1, ' ': 1, ArrowUp: -1, PageUp: -1 };

/** One screen at a time, like a film. `fly` moves the camera, `seen` hears which screen is there now. */
export function deck(fly: (to: number, turn: number) => void, seen: (index: number) => void) {
  const dots = the('#dots');
  let at = Math.max(0, slides.findIndex((s) => `#${s.id}` === location.hash)), isBusy = false, pushed = 0, quiet = 0;
  let touch: { x: number; y: number; up: boolean; down: boolean } | undefined;
  dots.innerHTML = slides.map((s) => `<a href="#${s.id}"><span>${s.dataset.name}</span></a>`).join('');

  const wait = (what: () => void, ms: number) => setTimeout(what, isCalm ? 0 : ms);
  function mark() {
    slides.forEach((s, i) => { s.classList.toggle('on', i === at); s.inert = i !== at; });
    [...dots.children].forEach((a, i) => { if (i === at) a.setAttribute('aria-current', 'true'); else a.removeAttribute('aria-current'); });
    for (const a of document.querySelectorAll<HTMLAnchorElement>('nav a.go')) a.toggleAttribute('data-on', a.hash === `#${slides[at].id}`);
    root.dataset.slide = String(at);
    seen(at);
  }
  function go(to: number) {
    const next = slides[to], old = slides[at];
    if (isBusy || to === at || !next) return;
    const turn = to > at ? 1 : -1;
    isBusy = true; at = to;
    for (const s of [old, next]) s.style.setProperty('--turn', String(turn));
    old.classList.add('leaving'); old.classList.remove('on'); old.inert = true; root.classList.add('rolling');
    fly(to, turn);
    history.replaceState(null, '', `#${next.id}`);
    wait(() => { next.scrollTop = turn > 0 ? 0 : next.scrollHeight; mark(); }, FLIGHT * 0.52);
    wait(() => { old.classList.remove('leaving'); root.classList.remove('rolling'); }, FLIGHT * 0.8);
    wait(() => { isBusy = false; }, FLIGHT);
  }
  /** A screen that is longer than the window is read to its end first. */
  const hasMore = (turn: number) => { const s = slides[at]; return turn > 0 ? s.scrollTop + s.clientHeight < s.scrollHeight - 2 : s.scrollTop > 2; };

  addEventListener('wheel', (e) => {
    if (e.ctrlKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
    // The rest of one push of a touchpad is not a second push.
    const turn = Math.sign(e.deltaY), now = performance.now(), isNew = now - quiet > 160;
    quiet = now;
    if (isBusy || hasMore(turn)) { pushed = 0; return; }
    pushed = (isNew || Math.sign(pushed) !== turn ? 0 : pushed) + e.deltaY * (e.deltaMode ? 30 : 1);
    if (Math.abs(pushed) > 60) { pushed = 0; go(at + turn); }
  }, { passive: true });
  addEventListener('touchstart', (e) => { const p = e.touches[0]; touch = { x: p.clientX, y: p.clientY, up: hasMore(-1), down: hasMore(1) }; }, { passive: true });
  addEventListener('touchend', (e) => {
    if (!touch) return;
    const p = e.changedTouches[0], y = touch.y - p.clientY, x = touch.x - p.clientX;
    if (Math.abs(y) > 60 && Math.abs(y) > Math.abs(x) * 1.4 && !(y > 0 ? touch.down : touch.up)) go(at + Math.sign(y));
    touch = undefined;
  }, { passive: true });
  addEventListener('keydown', (e) => {
    const on = e.target as Element;
    if (e.altKey || e.ctrlKey || e.metaKey || on.closest('input,[popover]') || (e.key === ' ' && on.closest('button,a'))) return;
    const turn = (TURNS[e.key] ?? 0) * (e.key === ' ' && e.shiftKey ? -1 : 1);
    if (turn && !hasMore(turn)) { e.preventDefault(); go(at + turn); }
    if (e.key === 'Home') go(0);
    if (e.key === 'End') go(slides.length - 1);
  });
  const find = (hash: string) => slides.findIndex((s) => `#${s.id}` === hash);
  document.addEventListener('click', (e) => {
    const link = (e.target as Element).closest<HTMLAnchorElement>('a[href^="#"]'), to = link ? find(link.hash) : -1;
    if (to >= 0) { e.preventDefault(); go(to); }
  });
  addEventListener('hashchange', () => go(find(location.hash)));
  root.classList.add('deck');
  mark();
  return { get at() { return at; } };
}
