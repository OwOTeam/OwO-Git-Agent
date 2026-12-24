import { useLayoutEffect, useRef, useState } from 'react';
import type { StorageLevel } from '../../api/types';
import { useI18n } from '../../i18n';
import { cellsOf, mainKind, treemap } from '../../lib/storage';

interface Props {
  level: StorageLevel;
  label: string;
  onOpen: (name: string) => void;
}

/**
 * Every folder and file as large as what it takes up. For the pointer only:
 * the list below it says and does the same for the keyboard and screen readers.
 */
export function Treemap({ level, label, onOpen }: Props) {
  const { t, size, percent } = useI18n();
  const box = useRef<HTMLDivElement>(null);
  const [area, setArea] = useState({ width: 0, height: 0 });
  const [at, setAt] = useState<number | null>(null);
  useLayoutEffect(() => {
    const element = box.current!;
    const measure = () => setArea({ width: element.clientWidth, height: element.clientHeight });
    measure();
    const sizes = new ResizeObserver(measure);
    sizes.observe(element);
    return () => sizes.disconnect();
  }, []);
  const cells = cellsOf(level);
  const boxes = treemap(
    cells.map((cell) => cell.size),
    area.width,
    area.height,
  );
  const [cell, place] = at === null ? [] : [cells[at], boxes[at]];
  return (
    <div className="treemap" ref={box} role="img" aria-label={label} onPointerLeave={() => setAt(null)}>
      {boxes.map(({ left, top, width, height }, index) => {
        const { entry, size: bytes } = cells[index]!;
        const [wide, high] = [(width / 100) * area.width, (height / 100) * area.height];
        return (
          <span
            key={entry?.name ?? ''}
            className="treemap__cell"
            data-of={entry ? mainKind(entry.space) : undefined}
            data-folder={entry?.folder || undefined}
            data-on={index === at || undefined}
            style={{ left: `${left}%`, top: `${top}%`, width: `${width}%`, height: `${height}%` }}
            onPointerEnter={() => setAt(index)}
            onClick={() => {
              setAt(null);
              if (entry?.folder) onOpen(entry.name);
            }}
          >
            <span className="treemap__fill">
              {wide > 60 && high > 30 && <strong>{entry?.name ?? t('storage.rest')}</strong>}
              {wide > 60 && high > 52 && <span>{size(bytes)}</span>}
            </span>
          </span>
        );
      })}
      {cell && place && (
        <span
          className="bars__tip"
          data-side={place.left + place.width / 2 > 50 ? 'left' : 'right'}
          style={{ left: `${place.left + place.width / 2}%`, top: `${Math.min(place.top + place.height / 2, 70)}%` }}
        >
          <strong>{cell.entry?.name ?? t('storage.rest')}</strong>
          <span>
            {size(cell.size)} · {percent(cell.size, level.size)}
          </span>
          {cell.entry && <span>{t(`storage.kind_${mainKind(cell.entry.space)}`)}</span>}
        </span>
      )}
    </div>
  );
}
