import './styles/base.css';
import './styles/screens.css';
import './styles/demos.css';
import './styles/show.css';
import './styles/small.css';
import { ask } from './demos/ask';
import { board } from './demos/board';
import { rehearse } from './demos/rehearse';
import { daytime, isDark, skyNow } from './daytime';
import { deck } from './deck';
import { films } from './films';
import type { Name } from './scene/office';
import type { Stage } from './scene/stage';
import { show } from './show';
import { isCalm, plain, t, the } from './texts';

const TONES: Partial<Record<Name, string>> = { owl: 'warn', squirrel: 'muted', hamster: 'muted' };
const tags = the('#tags'), office = the('#office'), bubble = the('#say'), plates = new Map<Name, HTMLElement>();
let stage: Stage | undefined, talking: Name | undefined;

function poke(name: Name) {
  talking = name; bubble.textContent = t(`crew.${name}.says`); bubble.hidden = false;
  for (const [who, plate] of plates) plate.toggleAttribute('data-on', who === name);
  stage?.poke(name);
}
for (const name of ['dog', 'octopus', 'cat', 'owl', 'squirrel', 'hamster'] as Name[]) {
  const plate = document.createElement('button');
  plate.className = 'tag'; plate.dataset.who = name; plate.style.setProperty('--tone', `var(--${TONES[name] ?? 'act-ink'})`);
  plate.innerHTML = `<b>${plain(t(`crew.${name}`))}</b><span>${plain(t(`crew.${name}.does`))}</span>`;
  plate.addEventListener('click', (e) => { e.stopPropagation(); poke(name); });
  tags.append(plate); plates.set(name, plate);
}
office.addEventListener('click', (e) => { if ((e.target as Element).closest('a,button')) return; const name = stage?.who(e.clientX, e.clientY); if (name) poke(name); });
office.addEventListener('pointermove', (e) => { if (e.pointerType === 'mouse') office.style.cursor = stage?.who(e.clientX, e.clientY) ? 'pointer' : ''; });

if (/Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent)) {
  const [linux, windows] = ['Linux', 'Windows'].map((s) => the(`[data-system=${s}]`));
  linux.classList.add('main'); windows.classList.remove('main'); linux.after(windows);
}
for (const a of document.querySelectorAll<HTMLAnchorElement>('#languages a')) a.addEventListener('click', (e) => {
  e.preventDefault();
  try { localStorage.setItem('language', a.hreflang.slice(0, 2)); } catch { /* The page still opens. */ }
  location.href = a.pathname + location.hash;
});

rehearse(); board(); ask();
const cards = films(), pictures = show();
const page = deck((to, turn) => stage?.fly(to, turn), (at) => { cards.seen(at === 1); pictures.seen(at === 5); });
daytime(() => { stage?.dress(skyNow(), isDark()); cards.dress(); pictures.dress(); });

/** The page can be read before the scene is there, and also on a computer that cannot paint it. */
async function open() {
  try {
    const { Stage } = await import('./scene/stage');
    const place = (el: HTMLElement, x: number, y: number) => { el.style.transform = `translate(${x}px, ${y}px) translate(-50%, -100%)`; };
    stage = new Stage(the<HTMLCanvasElement>('#gl'), { name(name, x, y) { const plate = name === 'star' ? the('#star') : plates.get(name); if (plate) place(plate, x, y); if (name === talking) place(bubble, x, y); } }, isCalm);
    stage.dress(skyNow(), isDark()); stage.start(page.at);
    if (import.meta.env.DEV) Object.assign(window, { stage });
    document.documentElement.classList.add('ready');
  } catch (error) {
    console.warn('Without the scene:', error);
    document.documentElement.classList.add('flat');
  }
}
void open();
