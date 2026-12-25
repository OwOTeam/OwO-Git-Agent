import { useMemo, type MouseEvent, type ReactNode } from 'react';
import { readBlocks, type PageLink } from '../../lib/markdown';
import type { LoadOnline } from '../../logic/onlinePictures';
import { BlockRows, type LoadPicture } from './Blocks';

interface Props {
  text: string;
  kind?: 'file' | 'wiki' | 'html';
  /** Pictures that lie next to the text. */
  load?: LoadPicture;
  /** From `useOnlinePictures`, and only for texts of a project. */
  online?: LoadOnline;
  /** Draws formulas and diagrams. Only for texts of a project as well. */
  figures?: boolean;
  link?: (address: string) => PageLink | null;
  /** Where links to other files lead, if they can be seen somewhere. */
  outside?: (address: string) => string | null;
  onLink?: (link: PageLink) => void;
  /** Stands next to the title. Only for texts that begin with one. */
  beside?: ReactNode;
}

const nothing: LoadPicture = () => Promise.resolve(null);

/** Written text as it is meant to be read. It may come from anybody. */
export function Prose({ text, kind = 'file', load = nothing, online, figures, link, outside, onLink, beside }: Props) {
  const rows = useMemo(() => {
    const blocks = kind === 'html' ? [{ key: text, html: text }] : readBlocks(text, kind, figures);
    return blocks.map((block) => ({ type: 'same' as const, before: block, after: block }));
  }, [text, kind, figures]);
  const pictures = useMemo(() => ({ before: load, after: load, online, figures }), [load, online, figures]);
  const follow = (event: MouseEvent) => {
    const target = (event.target as Element).closest<HTMLElement>('a[data-name]');
    if (!target) return;
    event.preventDefault();
    const { page = null, name = '', anchor = '', opens } = target.dataset;
    onLink?.({ page, name, anchor, file: opens });
  };
  // Links are real links, so the keyboard reaches them and clicks as well.
  return (
    <div className="prose-text" onClick={follow}>
      {beside && (
        <div className="prose-title">
          <BlockRows rows={rows.slice(0, 1)} both={false} {...{ pictures, link, outside }} />
          {beside}
        </div>
      )}
      <BlockRows rows={beside ? rows.slice(1) : rows} both={false} {...{ pictures, link, outside }} />
    </div>
  );
}
