/** Wide enough for every menu in every language. */
const WIDEST = 200, GAP = 12;

/**
 * Puts a menu under the button that opens it. CSS could do this alone with anchors, but not every browser
 * knows which button belongs to a menu, and then the menu lands in the corner of the window.
 */
export function menus() {
  for (const button of document.querySelectorAll<HTMLButtonElement>('button[popovertarget]')) {
    const menu = document.getElementById(button.getAttribute('popovertarget')!)!;
    const place = () => {
      const at = button.getBoundingClientRect(), wide = document.documentElement.clientWidth;
      menu.style.top = `${at.bottom + 10}px`;
      menu.style.right = `${Math.max(GAP, Math.min(wide - at.right, wide - WIDEST - GAP))}px`;
    };
    // Before it is shown, not after: otherwise it is painted once in another place. It has no size yet, so its
    // right edge is what counts.
    menu.addEventListener('beforetoggle', (e) => { if ((e as ToggleEvent).newState === 'open') place(); });
    addEventListener('resize', () => { if (menu.matches(':popover-open')) place(); });
  }
}
