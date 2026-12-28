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
    const measure = () => {
      // The tab bar floats a little above the edge of the window.
      const below = height === '--tab' && bar.offsetHeight ? innerHeight - bar.getBoundingClientRect().bottom + 4 : 0;
      app.style.setProperty(height, `${Math.ceil(bar.offsetHeight + below)}px`);
      if (height === '--top') barsChanged();
    };
    const watch = new ResizeObserver(measure);
    watch.observe(bar);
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
