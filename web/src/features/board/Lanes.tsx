import { useCallback, useRef } from 'react';
import { useI18n } from '../../i18n';
import { STAGES } from '../../lib/places';
import './lanes.css';

/** Packed chooses the shortest column. Keep that choice until the available
 * width changes, even when a search hides the board or the user visits Desks.
 * The height of each lane still follows its cards. */
export function useLanes(holding: boolean) {
  const saved = useRef<{ width: number; tracks: number[] } | null>(null);
  return useCallback((box: HTMLDivElement | null) => {
    if (!box || holding) return;
    const lanes = [...box.querySelectorAll<HTMLElement>(':scope > .packed > section')];
    let placed = 0;
    const arrange = () => {
      const width = box.clientWidth;
      if (!width || width === placed) return;
      placed = width;
      if (!saved.current || width !== saved.current.width) {
        for (const lane of lanes) delete lane.dataset.laneTrack;
        const starts = lanes.map((lane) => lane.offsetLeft);
        const across = [...new Set(starts)];
        saved.current = { width, tracks: starts.map((left) => across.indexOf(left) + 1) };
      }
      const { tracks } = saved.current;
      lanes.forEach((lane, index) => {
        lane.dataset.laneTrack = String(tracks[index]);
      });
    };
    arrange();
    const sizes = new ResizeObserver(arrange);
    sizes.observe(box);
    return () => sizes.disconnect();
  }, [holding]);
}

/** Before the first card, show the stages without five empty drop targets. */
export function LanePreview() {
  const { t } = useI18n();
  return (
    <div className="lane-preview" data-tour="board-lanes">
      {STAGES.map((stage) => <span key={stage}>{t(`board.stage_${stage}`)}</span>)}
    </div>
  );
}
