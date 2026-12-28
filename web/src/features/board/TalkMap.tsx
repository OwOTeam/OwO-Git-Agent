import { Maximize, Minus, Plus } from 'lucide-react';
import { useLayoutEffect, type CSSProperties } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { toSeeFirst } from '../../lib/actors';
import { keyOf } from '../../lib/bonds';
import type { BoardState } from '../../logic/board';
import type { Conversations } from '../../logic/conversations';
import { useSheet } from '../../logic/sheet';
import { ARRANGEMENTS, useTalkMap, type Arrangement } from '../../logic/talkMap';
import { useKit } from '../../parts/kit';
import { useBrings } from '../../parts/useBrings';
import { BondWindow } from './Bonds';
import { FreeMap } from './FreeMap';
import { MapLines } from './MapLines';
import { SharedFiles } from './SharedFiles';
import { SharedMap } from './SharedMap';
import { TreeMap } from './TreeMap';
import './map.css';

interface Props {
  project: Project;
  state: BoardState;
  talks: Conversations;
}

/** Between two columns of the tree. With lines, there is room for three of them beside each other. */
const GAP = 40;
const WIDE_GAP = 96;

const MANNERS = { tree: 'tree', shared: 'columns', free: 'free' } as const;

/** How the conversations are connected, arranged in one of three ways. */
export default function TalkMap({ project, state, talks }: Props) {
  const { t, percent } = useI18n();
  const { Button, IconButton, Views, names } = useKit();
  const map = useTalkMap(project, state, talks);
  const { arrangement, lines, bond } = map;
  const { area, sheet, scale, smaller, larger, fit, handlers } = useSheet(arrangement, () => toSeeFirst(talks.actors).map(keyOf));
  // Keep the leader in view vertically. When the tree is too wide, the part to
  // lose on the left is the project name, before any name or state on the right.
  useLayoutEffect(() => {
    const frame = area.current;
    if (arrangement !== 'tree' || !frame || frame.scrollWidth <= frame.clientWidth) return;
    const bounds = frame.getBoundingClientRect();
    const edge = bounds.left + frame.clientLeft + frame.clientWidth;
    let right = edge;
    for (const node of frame.querySelectorAll('[data-box]')) {
      const box = node.getBoundingClientRect();
      if (box.bottom > bounds.top && box.top < bounds.bottom) right = Math.max(right, box.right);
    }
    if (right > edge) frame.scrollBy({ left: right - edge + 12, behavior: 'instant' });
  }, [arrangement]);
  // The lines are measured, so nothing here may slide. What a click unfolds fades in.
  const brings = useBrings(map);
  const gap = lines.length ? WIDE_GAP : GAP;
  const note = arrangement === 'shared' ? 'talks.map_shared' : lines.some(({ kind }) => kind !== 'known') ? 'talks.map_lines' : 'talks.map_solid';
  return (
    <div className="talk-map">
      <div className="talk-map__bar">
        <Views
          label={t('talks.arrangement')}
          value={arrangement}
          options={ARRANGEMENTS.map((id) => ({ id, label: t(`talks.arrange_${id}`) }))}
          onChange={(id) => map.arrange(id as Arrangement)}
        />
        <div className="talk-map__zoom" role="group" aria-label={t('preview.zoom')}>
          <IconButton icon={Minus} label={t('preview.smaller')} disabled={!smaller} onClick={() => smaller?.()} />
          <span className="talk-map__scale">{percent(scale, 1)}</span>
          <IconButton icon={Plus} label={t('preview.larger')} disabled={!larger} onClick={() => larger?.()} />
        </div>
        <Button kind="quiet" icon={Maximize} onClick={fit}>
          {t('talks.map_fit')}
        </Button>
      </div>
      <div className="talk-map__area" ref={area} role="region" aria-label={t('talks.way_map')} tabIndex={0} {...handlers}>
        <div className="talk-map__sheet" ref={sheet} onClickCapture={brings} style={{ zoom: scale, '--map-gap': `${gap}px` } as CSSProperties}>
          {arrangement === 'tree' && <TreeMap project={project} map={map} />}
          {arrangement === 'shared' && <SharedMap state={state} map={map} />}
          {arrangement === 'free' && <FreeMap map={map} />}
          <MapLines key={arrangement} scale={scale} manner={MANNERS[arrangement]} lines={lines} />
        </div>
      </div>
      <p className={names.muted}>{t(note)}</p>
      {map.listed !== null && <SharedFiles project={project} map={map} folder={map.listed} />}
      {bond && <BondWindow bond={bond} state={state} talks={talks} onOpen={map.open} onClose={map.close} />}
    </div>
  );
}
