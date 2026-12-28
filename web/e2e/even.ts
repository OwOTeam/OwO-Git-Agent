import type { Page } from '@playwright/test';

/** One place where parts that stand together do not keep the same edges. */
export interface Uneven {
  rule: string;
  where: string;
  by: string;
}

/**
 * What the eye takes for untidy. It only looks at what stands together:
 *  - "short": a filled or framed block that is nearly, but not quite, as wide as the place it stands in, or a
 *    switch that has a line of its own in a column, a card, a form or a window and does not fill it
 *  - "ragged": blocks or fields under each other that begin together and end apart
 *  - "choices": the choices of one card that differ in width
 *  - "broken": a switch with several parts, or a group of buttons, whose last line has one of them alone although there is room
 *  - "inset": a button without a ground at the end of a line, whose words end before what stands above or below
 */
export const uneven = (page: Page): Promise<Uneven[]> =>
  page.evaluate(() => {
    const NEAR = 2;
    const found: { rule: string; where: string; by: string }[] = [];
    const nameOf = (element: Element) => {
      const parts: string[] = [];
      for (let at: Element | null = element; at && at !== document.body && parts.length < 4; at = at.parentElement) {
        const classes = [...at.classList].filter((one) => !/\d{3,}/.test(one)).slice(0, 3);
        parts.unshift(at.tagName.toLowerCase() + classes.map((one) => `.${one}`).join(''));
      }
      return parts.join(' > ');
    };
    const say = (rule: string, element: Element, by: string) => found.push({ rule, where: nameOf(element), by });
    const isSeen = (element: Element) => {
      const box = element.getBoundingClientRect();
      if (box.width < 8 || box.height < 8 || box.bottom < 0 || box.top > innerHeight) return false;
      const style = getComputedStyle(element);
      return style.visibility === 'visible' && Number(style.opacity) > 0.05 && style.position !== 'absolute' && style.position !== 'fixed' && style.display !== 'inline';
    };
    const clear = (colour: string) => /rgba\(.*, 0\)$|^transparent$/.test(colour);
    const hasGround = (element: Element) => {
      const style = getComputedStyle(element);
      const framed = parseFloat(style.borderLeftWidth) > 0 && parseFloat(style.borderRightWidth) > 0 && !clear(style.borderRightColor);
      return framed || !clear(style.backgroundColor) || /rgb/.test(style.boxShadow) || style.backdropFilter !== 'none';
    };
    const inner = (element: Element) => {
      const box = element.getBoundingClientRect();
      const style = getComputedStyle(element);
      return {
        left: box.left + parseFloat(style.borderLeftWidth) + parseFloat(style.paddingLeft),
        right: box.right - parseFloat(style.borderRightWidth) - parseFloat(style.paddingRight) - (element instanceof HTMLElement ? element.offsetWidth - element.clientWidth - parseFloat(style.borderLeftWidth) - parseFloat(style.borderRightWidth) : 0),
      };
    };
    // The window on top is what one looks at.
    const top = [...document.querySelectorAll('dialog[open]')].at(-1) ?? document.body;
    for (const place of [top, ...top.querySelectorAll('*')]) {
      // In a conversation each side has its own edge, and what is written follows its own rules.
      if (place.closest('svg, table, .prose, .md-text, .cm-editor, .xterm, canvas') || place.matches('.assistant__messages, .talk')) continue;
      const parts = [...place.children].filter(isSeen);
      if (parts.length < 1 || !place.getBoundingClientRect().width) continue;
      const room = inner(place);
      const width = room.right - room.left;
      const boxes = parts.map((part) => ({ part, box: part.getBoundingClientRect() }));
      const stacked = boxes.every(({ box }, at) => !at || box.top >= boxes[at - 1]!.box.bottom - 1);
      if (stacked && width > 160) {
        // A bar shows an amount, so its length has a meaning. A switch is looked at below.
        const blocks = boxes.filter(({ part, box }) => hasGround(part) && box.height > 20 && !part.matches('button, a, .tag, .badge, .seg, svg, img, [role=switch]'));
        for (const { part, box } of blocks) {
          const left = box.left - room.left;
          const right = room.right - box.right;
          if (box.width > width * 0.6 && left + right > NEAR && Math.abs(left - right) > NEAR && right > NEAR) say('short', part, `${Math.round(right)} of ${Math.round(width)}`);
        }
        // On a page as wide as the window it is as wide as its words, and a bar that floats is as wide as its parts.
        const isNarrow = place.closest('.split__list, .card, .panel, form, dialog, [role=dialog]') || (place.closest('.left') && width < 600);
        // Half scrolled away, its title is out of sight, and the switch only seems to have the line alone.
        const isWhole = place.getBoundingClientRect().top >= 0;
        for (const { part, box } of boxes) {
          if (isWhole && part.matches('.seg') && isNarrow && getComputedStyle(place).position !== 'absolute' && width - box.width > NEAR) say('short', part, `${Math.round(width - box.width)} of ${Math.round(width)}`);
        }
        for (let at = 1; at < blocks.length; at++) {
          const [a, b] = [blocks[at - 1]!.box, blocks[at]!.box];
          const [left, right] = [Math.abs(a.left - b.left), Math.abs(a.right - b.right)];
          // What begins further in belongs to what is above it.
          if (left <= NEAR && right > NEAR) say('ragged', blocks[at]!.part, `${Math.round(left)} / ${Math.round(right)}`);
        }
      }
      // Buttons and parts of a switch that need more than one line
      // Where they may not wrap, one of them is only higher than the other.
      const { display, flexWrap } = getComputedStyle(place);
      const controls = boxes.filter(({ part }) => part.matches('button, a') && display === 'flex' && flexWrap !== 'nowrap');
      if (controls.length > 1 && controls.length === boxes.length) {
        const lines = new Map<number, number>();
        for (const { box } of controls) {
          const line = [...lines.keys()].find((one) => Math.abs(one - box.top) < 12) ?? box.top;
          lines.set(line, (lines.get(line) ?? 0) + box.width);
        }
        const all = [...lines.values()];
        const alone = controls.filter(({ box }) => Math.abs([...lines.keys()].at(-1)! - box.top) < 12).length;
        if (all.length > 1 && !stacked && width > 400 && !place.matches('p, li') && alone === 1 && all.at(-1)! < Math.max(...all) * 0.55) say('broken', place, `${all.map(Math.round).join(' / ')} of ${Math.round(width)}`);
      }
      // The words of a quiet button at the end of a line
      const last = boxes.at(-1)!;
      // A line that is only as wide as its words has no edge of its own.
      const fills = !place.parentElement || inner(place.parentElement).right - place.getBoundingClientRect().right < 12;
      if (fills && !stacked && !hasGround(place) && !place.closest('.tabs, [role=tablist], .seg, .tag-sum__parts') && last.part.matches('button:not(.glass)') && !hasGround(last.part) && last.part.textContent?.trim()) {
        const words = last.box.right - parseFloat(getComputedStyle(last.part).paddingRight);
        const gap = room.right - words;
        // With the margin of `parts/edges.css` its words would stand on the edge, so it only happens to end near it.
        const isMoved = parseFloat(getComputedStyle(last.part).marginRight) < 0;
        if (!isMoved && room.right - last.box.right < NEAR && gap > 6) say('inset', last.part, `${Math.round(gap)}`);
      }
    }
    for (const card of top.querySelectorAll('.card, .panel, form, fieldset')) {
      const choices = [...card.querySelectorAll('select')].filter((one) => isSeen(one) && one.closest('.card, .panel, form, fieldset') === card).map((one) => one.getBoundingClientRect());
      for (let at = 1; at < choices.length; at++) {
        const [a, b] = [choices[at - 1]!, choices[at]!];
        const oneEdge = Math.abs(a.left - b.left) <= NEAR || Math.abs(a.right - b.right) <= NEAR;
        if (b.top >= a.bottom && oneEdge && Math.abs(a.width - b.width) > NEAR) say('choices', card, `${Math.round(a.width)} / ${Math.round(b.width)}`);
      }
    }
    return found;
  });
