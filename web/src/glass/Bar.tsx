import { useLayoutEffect, useRef, type ComponentPropsWithoutRef, type ElementType } from 'react';
import { barsChanged } from '../lib/windows';

interface Props {
  as?: ElementType;
  /** Variable that receives the height, such as `--dock`. */
  height: '--top' | '--dock' | '--foot' | '--tab';
}

/**
 * Something that floats over scrolling content. Its real height goes into a
 * variable, so the content can scroll clear of it, also with larger text.
 */
export function Bar({ as: Tag = 'div', height, ...rest }: Props & ComponentPropsWithoutRef<'div'>) {
  const element = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const bar = element.current!;
    const app = bar.closest<HTMLElement>('.app')!;
    const views = height === '--top' ? bar.querySelector<HTMLElement>('.views > .tab-row') : null;
    const actions = views?.parentElement?.nextElementSibling;
    const measure = () => {
      if (views && actions) {
        const { paddingLeft, paddingRight, columnGap } = getComputedStyle(bar);
        const width = bar.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight);
        const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
        // Count whole tabs, even while they wrap. The width of the row itself
        // is already constrained and would oscillate between the two layouts.
        const tabs = [...views.querySelectorAll('[role=tab]')].map(elementWidth);
        const end = [...actions.children].map(elementWidth).filter(Boolean);
        bar.dataset.lines = toolbarLines(width, rowWidth(tabs, views), rowWidth(end, actions), parseFloat(columnGap), rem);
      }
      // The tab bar floats a little above the edge of the window.
      const below = height === '--tab' && bar.offsetHeight ? innerHeight - bar.getBoundingClientRect().bottom + 4 : 0;
      app.style.setProperty(height, `${Math.ceil(bar.offsetHeight + below)}px`);
      if (height === '--top') barsChanged();
    };
    const watch = new ResizeObserver(measure);
    watch.observe(bar);
    if (views && actions) {
      watch.observe(views);
      for (const item of [...views.children, ...actions.children]) watch.observe(item);
    }
    addEventListener('resize', measure);
    measure();
    return () => {
      watch.disconnect();
      removeEventListener('resize', measure);
      app.style.removeProperty(height);
    };
  }, [height]);
  return <Tag ref={element} {...rest} />;
}

const elementWidth = (item: Element) => item.getBoundingClientRect().width;

function rowWidth(widths: number[], row: Element) {
  const gap = parseFloat(getComputedStyle(row).columnGap) || 0;
  return widths.reduce((total, width) => total + width, 0) + gap * Math.max(0, widths.length - 1);
}

/** Equal space on both sides keeps the tabs centred. Reserve 10rem for the title. */
export function toolbarLines(width: number, tabs: number, actions: number, gap: number, rem: number) {
  return Math.ceil(tabs + 2 * (Math.max(actions, 10 * rem) + gap)) > width ? 'two' : 'one';
}
