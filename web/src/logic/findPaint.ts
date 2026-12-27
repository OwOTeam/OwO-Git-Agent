import { isMoving } from '../lib/appearance';

const ALL = 'owo-find';
const CURRENT = 'owo-find-current';

interface HighlightRegistry {
  set: (name: string, value: HighlightInstance) => void;
  delete: (name: string) => void;
}

interface HighlightInstance {
  priority: number;
}

type HighlightCtor = new (...ranges: AbstractRange[]) => HighlightInstance;

function registry(): { map: HighlightRegistry; Ctor: HighlightCtor } | null {
  const css = globalThis.CSS as (typeof CSS & { highlights?: HighlightRegistry }) | undefined;
  const Ctor = (globalThis as { Highlight?: HighlightCtor }).Highlight;
  if (!css?.highlights || typeof Ctor !== 'function') return null;
  return { map: css.highlights, Ctor };
}

export const supportsHighlights = () => registry() !== null;

let owner: number | null = null;

/** Paints all matches and the current match via CSS Custom Highlight API without changing the DOM. */
export function paintHighlights(id: number, all: Range[], current: Range | null): boolean {
  const api = registry();
  if (!api) return false;
  owner = id;
  if (all.length) {
    const matches = new api.Ctor(...all);
    matches.priority = 0;
    api.map.set(ALL, matches);
  } else {
    api.map.delete(ALL);
  }
  if (current) {
    const active = new api.Ctor(current);
    active.priority = 1;
    api.map.set(CURRENT, active);
  } else {
    api.map.delete(CURRENT);
  }
  return true;
}

/** Clears highlights only if this find bar still owns them. */
export function clearHighlights(id: number) {
  if (owner !== id) return;
  owner = null;
  const api = registry();
  api?.map.delete(ALL);
  api?.map.delete(CURRENT);
}

/** Fallback for browsers without CSS Custom Highlight API: moves the selection without stealing input focus. */
export function selectFallback(range: Range | null) {
  const selection = getSelection();
  if (!selection) return;
  selection.removeAllRanges();
  if (range) selection.addRange(range);
}

const MARGIN = 24;

function isScrollable(style: CSSStyleDeclaration, axis: 'x' | 'y'): boolean {
  const value = axis === 'x' ? style.overflowX : style.overflowY;
  return value === 'auto' || value === 'scroll' || value === 'overlay';
}

/**
 * Scrolls every enclosing scrollable container vertically and horizontally so
 * the matched range is clearly visible and not covered by a sticky bar.
 */
export function scrollMatchIntoView(range: Range, bar?: HTMLElement | null) {
  const rect = range.getBoundingClientRect();
  if (!rect.width && !rect.height) return;
  const behavior: ScrollBehavior = isMoving() ? 'smooth' : 'instant';
  const sticky = bar?.closest('.find-bar-slot--sticky') ?? bar;
  const barBottom = sticky && getComputedStyle(sticky).position === 'sticky' ? sticky.getBoundingClientRect().bottom : 0;

  let left = rect.left;
  let right = rect.right;
  let top = rect.top;
  let bottom = rect.bottom;

  const start = range.startContainer;
  let node: HTMLElement | null = start instanceof HTMLElement ? start : start.parentElement;
  while (node && node !== document.documentElement && node !== document.body) {
    const style = getComputedStyle(node);
    const canY = isScrollable(style, 'y') && node.scrollHeight > node.clientHeight + 1;
    const canX = isScrollable(style, 'x') && node.scrollWidth > node.clientWidth + 1;
    if (canY || canX) {
      const box = node.getBoundingClientRect();
      const padTop = Number.parseFloat(style.scrollPaddingTop) || 0;
      const padBottom = Number.parseFloat(style.scrollPaddingBottom) || 0;
      const visibleBottom = box.bottom - padBottom;
      const visibleTop = Math.min(Math.max(box.top + padTop, barBottom), visibleBottom);
      const visibleLeft = box.left;
      const visibleRight = box.right;
      let nextTop = node.scrollTop;
      let nextLeft = node.scrollLeft;

      if (canY) {
        if (top < visibleTop + MARGIN) {
          nextTop += top - visibleTop - Math.max(MARGIN, (visibleBottom - visibleTop) * 0.25);
        } else if (bottom > visibleBottom - MARGIN) {
          nextTop += bottom - visibleBottom + Math.max(MARGIN, (visibleBottom - visibleTop) * 0.25);
        }
        nextTop = Math.max(0, Math.min(nextTop, node.scrollHeight - node.clientHeight));
      }
      if (canX) {
        if (left < visibleLeft + MARGIN) {
          nextLeft += left - visibleLeft - MARGIN;
        } else if (right > visibleRight - MARGIN) {
          nextLeft += right - visibleRight + MARGIN;
        }
        nextLeft = Math.max(0, Math.min(nextLeft, node.scrollWidth - node.clientWidth));
      }

      if (Math.abs(nextTop - node.scrollTop) > 1 || Math.abs(nextLeft - node.scrollLeft) > 1) {
        const dy = nextTop - node.scrollTop;
        const dx = nextLeft - node.scrollLeft;
        node.scrollTo({ top: nextTop, left: nextLeft, behavior });
        top -= dy;
        bottom -= dy;
        left -= dx;
        right -= dx;
      }
    }
    node = node.parentElement;
  }
}
