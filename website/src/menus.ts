/**
 * Puts a menu under the button that opens it. CSS could do this alone with anchors, but not every browser
 * knows which button belongs to a menu, and then the menu lands in the corner of the window.
 */
export function menus() {
  for (const button of document.querySelectorAll<HTMLButtonElement>('button[popovertarget]')) {
    const menu = document.getElementById(button.getAttribute('popovertarget')!)!;
    const place = () => {
      const at = button.getBoundingClientRect(), gap = 12;
      const left = Math.min(Math.max(at.right - menu.offsetWidth, gap), innerWidth - menu.offsetWidth - gap);
      menu.style.left = `${left}px`; menu.style.top = `${at.bottom + 10}px`; menu.style.right = 'auto';
    };
    // It is painted only after this, so nobody sees it move.
    menu.addEventListener('toggle', () => { if (menu.matches(':popover-open')) place(); });
    addEventListener('resize', () => { if (menu.matches(':popover-open')) place(); });
  }
}
