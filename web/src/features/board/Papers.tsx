import { FileText, ListChecks } from 'lucide-react';
import { useState } from 'react';
import type { Card } from '../../api/types';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { useOpenFile } from '../../logic/openFile';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';
import './board.css';

/** Which plans and lists of the project are on the board. */
export function PaperChoice({ state }: { state: BoardState }) {
  const { t } = useI18n();
  const { Button, Window, names } = useKit();
  const [open, setOpen] = useState(false);
  /** Shown at once, before the board has followed. */
  const [chosen, choose] = useState<{ path: string; used: boolean } | null>(null);
  const files = state.board?.files ?? [];
  const use = async (path: string, used: boolean) => {
    choose({ path, used });
    await state.useFile(path, used);
    choose(null);
  };
  return (
    <>
      <Button kind="quiet" icon={ListChecks} onClick={() => setOpen(true)}>
        {t('papers.title')}
      </Button>
      {open && (
        <Window title={t('papers.title')} onClose={() => setOpen(false)}>
          <p>{t(files.length ? 'papers.text' : 'papers.none')}</p>
          {files.length > 0 && (
            <ul className="papers">
              {files.map((file) => (
                <li key={file.path}>
                  <label className={names.check}>
                    <Tick
                      type="checkbox"
                      checked={chosen?.path === file.path ? chosen.used : file.used}
                      busy={state.busy !== null}
                      onChange={(event) => void use(file.path, event.target.checked)}
                    />
                    <span className="break-anywhere">{file.path}</span>
                  </label>
                </li>
              ))}
            </ul>
          )}
          <p className={names.muted}>{t('papers.usual')}</p>
        </Window>
      )}
    </>
  );
}

/** How far a plan has come. A list has a card for each box, so it needs none. */
export function CardProgress({ card }: { card: Card }) {
  const { t } = useI18n();
  if (!card.file?.all || card.finished.length) return null;
  const { done, all } = card.file;
  return (
    <span
      className="card-progress"
      role="meter"
      aria-label={t('board.file_progress', { done, all })}
      aria-valuemin={0}
      aria-valuemax={all}
      aria-valuenow={done}
    >
      <span style={{ width: `${(done / all) * 100}%` }} />
    </span>
  );
}

/** Where a card stands in the files, with the way there. */
export function CardFile({ card, leave }: { card: Card; leave: () => Promise<boolean> }) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const show = useOpenFile();
  if (!card.file) return null;
  const { path, line } = card.file;
  return (
    <div className="card-file">
      <span>
        <strong className="break-anywhere">{path}</strong>
        {line !== null && <span className={names.muted}>{t('board.file_line', { line })}</span>}
      </span>
      <Button
        icon={FileText}
        onClick={() => void leave().then((isSaved) => isSaved && show(path))}
      >
        {t('board.open_file')}
      </Button>
    </div>
  );
}
