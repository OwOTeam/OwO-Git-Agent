import { topWindow } from './windows';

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
  // A window that closes at this very moment is gone by then.
  const enter = setTimeout(() => (topWindow() ?? document.body).append(place));
  const speak = setTimeout(() => (place.textContent = words), FIRST);
  return () => {
    clearTimeout(enter);
    clearTimeout(speak);
    place.remove();
  };
}
