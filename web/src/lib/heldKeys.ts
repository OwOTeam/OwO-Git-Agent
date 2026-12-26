/** What Enter presses. In a field it sends the form. A field with several lines is none of these. */
const BY_ENTER = 'button, a[href], summary, [role=button], input';
/** What the space bar presses. In a field it writes, and elsewhere it scrolls. */
const BY_SPACE = 'button, summary, [role=button]';

const presses = ({ key, target }: KeyboardEvent) => {
  const places = key === 'Enter' ? BY_ENTER : key === ' ' ? BY_SPACE : null;
  return places !== null && target instanceof Element && target.matches(places);
};

/**
 * A key that is held presses once. The browser would press again and again, and
 * by then something else can be there: the button has another meaning, or a
 * question has come up and its answer has the focus. One listener serves both
 * interfaces and every kind of button, so none can be forgotten.
 */
export function pressOnce() {
  const listen = (event: KeyboardEvent) => {
    if (!event.repeat || !presses(event)) return;
    event.preventDefault();
    // Those who listen themselves are not told either.
    event.stopPropagation();
  };
  document.addEventListener('keydown', listen, true);
  return () => document.removeEventListener('keydown', listen, true);
}
