import './styles/base.css';
import './styles/screens.css';
import './styles/demos.css';
import './styles/show.css';
import './styles/stars.css';
import './styles/small.css';
import { ask } from './demos/ask';
import { board } from './demos/board';
import { rehearse } from './demos/rehearse';
import { daytime, isDark, skyNow } from './daytime';
import { cinema } from './cinema';
import { deck } from './deck';
import { films } from './films';
import type { Name } from './scene/office';
import type { Stage } from './scene/stage';
import { menus } from './menus';
import { show } from './show';
import { stars } from './stars';
import { isCalm, plain, t, the } from './texts';

const CREW: Record<Name, true> = { dog: true, octopus: true, cat: true, owl: true, squirrel: true, hamster: true, robot: true };
const TONES: Partial<Record<Name, string>> = { owl: 'warn', squirrel: 'muted', hamster: 'muted' };
const tags = the('#tags'), office = the('#office'), bubble = the('#say'), plates = new Map<Name, HTMLElement>();
let stage: Stage | undefined, quiet = 0;

function say(key: string, who?: Name) {
  clearTimeout(quiet);
  bubble.textContent = t(key); bubble.hidden = false;
  for (const [name, plate] of plates) plate.toggleAttribute('data-on', name === who);
  quiet = window.setTimeout(() => { bubble.hidden = true; for (const plate of plates.values()) plate.removeAttribute('data-on'); }, 5200);
}
function poke(name: Name) { stage?.poke(name); say(`crew.${name}.says`, name); }
/** A click somewhere in the office. */
function touch(x: number, y: number) {
  if (stage?.isStar(x, y)) { star.open(); return; }
  const hit = stage?.who(x, y);
  if (!hit) return;
  if (hit.name in CREW) { poke(hit.name as Name); return; }
  stage!.touch(hit.root); say(`toy.${hit.name}`);
}
for (const name of ['dog', 'octopus', 'cat', 'owl', 'squirrel', 'hamster'] as Name[]) {
  const plate = document.createElement('button');
  plate.className = 'tag'; plate.dataset.who = name; plate.style.setProperty('--tone', `var(--${TONES[name] ?? 'act-ink'})`);
  plate.innerHTML = `<b>${plain(t(`crew.${name}`))}</b><span>${plain(t(`crew.${name}.does`))}</span>`;
  plate.addEventListener('click', (e) => { e.stopPropagation(); poke(name); });
  tags.append(plate); plates.set(name, plate);
}
office.addEventListener('click', (e) => { if (!(e.target as Element).closest('a,button')) touch(e.clientX, e.clientY); });
let looked = 0;
office.addEventListener('pointermove', (e) => {
  // Looking through the whole office for every pixel would be too much.
  if (e.pointerType !== 'mouse' || e.timeStamp - looked < 70) return;
  looked = e.timeStamp;
  office.style.cursor = stage?.isStar(e.clientX, e.clientY) || stage?.who(e.clientX, e.clientY) ? 'pointer' : '';
});

if (/Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent)) {
  const [linux, windows] = ['Linux', 'Windows'].map((s) => the(`[data-system=${s}]`));
  linux.classList.add('main'); windows.classList.remove('main'); linux.after(windows);
}
for (const a of document.querySelectorAll<HTMLAnchorElement>('#languages a')) a.addEventListener('click', (e) => {
  e.preventDefault();
  try { localStorage.setItem('language', a.hreflang.slice(0, 2)); } catch { /* The page still opens. */ }
  location.href = a.pathname + location.hash;
});

rehearse(); board(); ask(); cinema(); menus();
const cards = films(), pictures = show();
const page = deck((to, turn) => { star.finish(); stage?.fly(to, turn); }, (at) => { cards.seen(at === 1); pictures.seen(at === 5); });
const sky = daytime(() => { stage?.dress(skyNow(), isDark()); cards.dress(); pictures.dress(); });

const star = stars(() => stage, sky);

/** The page can be read before the scene is there, and also on a computer that cannot paint it. */
async function open() {
  try {
    const { Stage } = await import('./scene/stage');
    const place = (el: HTMLElement, x: number, y: number) => { el.style.transform = `translate(${x}px, ${y}px) translate(-50%, -100%)`; };
    stage = new Stage(the<HTMLCanvasElement>('#gl'), { name(name, x, y) { const plate = name === 'say' ? bubble : name === 'star' ? the('#star') : plates.get(name); if (plate) place(plate, name === 'say' ? Math.min(Math.max(x, 128), innerWidth - 128) : x, y); }, away(name, isAway) { plates.get(name)?.classList.toggle('away', isAway); }, near(isNear) { the('#star').classList.toggle('near', isNear); } }, isCalm);
    stage.dress(skyNow(), isDark()); stage.start(page.at);
    if (import.meta.env.DEV) Object.assign(window, { stage });
    document.documentElement.classList.add('ready');
    void star.visit(() => page.at === 0 && !document.hidden);
  } catch (error) {
    console.warn('Without the scene:', error);
    document.documentElement.classList.add('flat');
  }
}
void open();
