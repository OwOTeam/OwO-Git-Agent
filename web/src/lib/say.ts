import { windowInPage } from './windows';

/** Text that comes together with its place is often not read. */
const FIRST = 120;

/**
 * Reads a sentence out to those who cannot see, once. While a window is open,
 * the browser silences everything outside of it, so the sentence goes into it.
 * Returns what takes it away again.
 */
export function say(words: string): () => void {
  const place = document.createElement('p');
  place.className = 'visually-hidden sr';
  place.setAttribute('role', 'status');
  const enter = () => (windowInPage() ?? document.body).append(place);
  enter();
  const speak = setTimeout(() => {
    // The window has closed in the meantime, and has taken it along.
    if (!place.isConnected) enter();
    place.textContent = words;
  }, FIRST);
  return () => {
    clearTimeout(speak);
    place.remove();
  };
}
