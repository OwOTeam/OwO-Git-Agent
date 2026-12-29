import { shot } from './shots';
import { isCalm, the } from './texts';

/** Three cards. Each one shows a film of the real program: while the pointer is on it, or until the next click. */
export function films() {
  const slide = the('#git'), screen = the('#screen'), cards = [...the('#picks').children] as HTMLElement[], figures = [...screen.querySelectorAll<HTMLElement>('figure')];
  let pinned = -1, shown = -1;

  function load(figure: HTMLElement) {
    const video = the<HTMLVideoElement>('video', figure), film = shot(figure.dataset.film!, 'webm');
    if (video.getAttribute('src') !== film) { video.poster = shot(figure.dataset.film!); video.src = film; }
    return video;
  }
  function show(index: number) {
    if (index === shown) return;
    shown = index;
    screen.classList.toggle('open', index >= 0); screen.inert = index < 0;
    cards.forEach((card, i) => card.setAttribute('aria-expanded', String(i === index)));
    figures.forEach((figure, i) => {
      if (index >= 0) { figure.classList.toggle('on', i === index); figure.inert = i !== index; }
      if (i !== index) { the<HTMLVideoElement>('video', figure).pause(); return; }
      const video = load(figure);
      video.currentTime = 0;
      // Without motion the first picture stands, and the visitor can start the film.
      if (isCalm) video.controls = true; else video.play().catch(() => { video.controls = true; });
    });
  }
  const over = (e: Event) => cards.indexOf((e.target as Element).closest('button')!);
  the('#picks').addEventListener('pointerover', (e) => { if (e.pointerType === 'mouse' && over(e) >= 0) show(over(e)); });
  the('#picks').addEventListener('focusin', (e) => { if ((e.target as Element).matches(':focus-visible')) show(over(e)); });
  the('#picks').addEventListener('click', (e) => { const i = over(e); if (i >= 0) { pinned = pinned === i ? -1 : i; show(pinned); } });
  slide.addEventListener('pointermove', (e) => { if (e.pointerType === 'mouse' && !(e.target as Element).closest('#picks,#screen')) show(pinned); });
  slide.addEventListener('keydown', (e) => { if (e.key === 'Escape') { pinned = -1; show(-1); } });
  screen.inert = true;
  return {
    seen(isHere: boolean) { if (!isHere) { pinned = -1; show(-1); } },
    dress() { if (shown >= 0) { const again = shown; shown = -1; show(again); } },
  };
}
