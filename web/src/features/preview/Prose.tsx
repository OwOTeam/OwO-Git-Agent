import { useMemo, type MouseEvent } from 'react';
import { readBlocks, type PageLink } from '../../lib/markdown';
import { BlockRows, type LoadPicture } from './Blocks';

interface Props {
  text: string;
  kind?: 'file' | 'wiki' | 'html';
  /** Pictures that lie next to the text. */
  load?: LoadPicture;
  link?: (address: string) => PageLink | null;
  /** Where links to other files lead, if they can be seen somewhere. */
  outside?: (address: string) => string | null;
  onLink?: (link: PageLink) => void;
}

const nothing: LoadPicture = () => Promise.resolve(null);

/** Written text as it is meant to be read. It may come from anybody. */
export function Prose({ text, kind = 'file', load = nothing, link, outside, onLink }: Props) {
  const rows = useMemo(() => {
    const blocks = kind === 'html' ? [{ key: text, html: text }] : readBlocks(text, kind);
    return blocks.map((block) => ({ type: 'same' as const, before: block, after: block }));
  }, [text, kind]);
  const pictures = useMemo(() => ({ before: load, after: load }), [load]);
  const follow = (event: MouseEvent) => {
    const target = (event.target as Element).closest<HTMLElement>('a[data-name]');
    if (!target) return;
    event.preventDefault();
    const { page = null, name = '', anchor = '' } = target.dataset;
    onLink?.({ page, name, anchor });
  };
  // Links are real links, so the keyboard reaches them and clicks as well.
  return (
    <div className="prose-text" onClick={follow}>
      <BlockRows rows={rows} both={false} {...{ pictures, link, outside }} />
    </div>
  );
}
