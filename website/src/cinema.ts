import { the } from './texts';

/**
 * The film of the product page, in a window. It is fetched from there only after a click, so nobody loads it
 * for nothing. Without this script the button is a link to that page.
 */
export function cinema() {
  const box = the<HTMLDialogElement>('#cinema'), video = the<HTMLVideoElement>('video', box), failed = the('p', box);
  the('#watch').addEventListener('click', (e) => {
    if ((e as MouseEvent).ctrlKey || (e as MouseEvent).metaKey || (e as MouseEvent).shiftKey) return;
    e.preventDefault();
    failed.hidden = true; video.hidden = false;
    if (!video.src) { video.poster = video.dataset.src!.replace(/\.mp4$/, '.jpg'); video.preload = 'metadata'; video.src = video.dataset.src!; }
    box.showModal();
    // Some browsers want one more click for sound. The controls are there for that.
    video.play().catch(() => {});
  });
  video.addEventListener('error', () => { video.hidden = true; failed.hidden = false; video.removeAttribute('src'); });
  box.addEventListener('close', () => video.pause());
  box.addEventListener('click', (e) => { if (e.target === box || (e.target as Element).closest('[data-close]')) box.close(); });
}
