import { Check, Pencil, Square } from 'lucide-react';
import { useMemo, useState } from 'react';
import { WritingField } from './WritingField';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { shiftLines } from '../lib/hunks';
import { useRewrite, type Selected } from '../logic/rewrite';
import { useKit } from '../parts/kit';

const IDEAS = ['simpler', 'errors', 'comments'] as const;

interface Props {
  project: Project;
  /** Reads the selection at the moment of the click. */
  select: () => Selected;
  /** Lines of the file in front of the text. */
  skipped?: number;
  /** Receives the whole text with the new lines in it. */
  onUse: (text: string) => void;
}

/** Opens the window for what is selected. */
export function RewriteButton({ project, select, skipped, onUse }: Props) {
  const { t } = useI18n();
  const { Button } = useKit();
  const [selected, setSelected] = useState<Selected | null>(null);
  return (
    <>
      <Button icon={Pencil} onClick={() => setSelected(select())}>
        {t('rewrite.start')}
      </Button>
      {selected && <RewriteWindow {...{ project, selected, skipped, onUse }} onClose={() => setSelected(null)} />}
    </>
  );
}

interface WindowProps extends Pick<Props, 'project' | 'skipped' | 'onUse'> {
  selected: Selected;
  onClose: () => void;
}

/** The user says what to change, and sees the difference before it counts. */
function RewriteWindow({ project, selected, skipped = 0, onUse, onClose }: WindowProps) {
  const { t } = useI18n();
  const { Button, Claim, Diff, Field, Loading, Window, names } = useKit();
  const state = useRewrite(project, selected);
  const { result, running, wish } = state;
  const diff = useMemo(() => result && shiftLines(result.diff, skipped), [result, skipped]);
  const first = skipped + selected.before.split('\n').length;
  const last = first + selected.text.replace(/\n$/, '').split('\n').length - 1;
  return (
    <Window
      wide
      title={t('rewrite.title', { file: selected.path.split('/').at(-1)! })}
      stays={running || result !== null}
      onClose={onClose}
      footer={
        result && (
          <>
            <Button onClick={onClose}>{t('common.cancel')}</Button>
            <Button
              kind="primary"
              icon={Check}
              disabled={!result.diff.hunks.length}
              onClick={() => {
                onUse(selected.before + result.text + selected.after);
                onClose();
              }}
            >
              {t('rewrite.use')}
            </Button>
          </>
        )
      }
    >
      <form
        className={names.stack}
        onSubmit={(event) => {
          event.preventDefault();
          void state.ask(wish);
        }}
      >
        <Field label={t('rewrite.wish')} hint={t(first === last ? 'rewrite.line' : 'rewrite.lines', { first, last })}>
          <WritingField
            data-focus
            className={names.input}
            rows={2}
            value={wish}
            onChange={(event) => state.setWish(event.target.value)}
            onKeyDown={(event) => {
              if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing) return;
              event.preventDefault();
              event.currentTarget.form?.requestSubmit();
            }}
          />
        </Field>
        <div className={names.row}>
          {running ? (
            <Button kind="caution" icon={Square} onClick={state.stop}>{t('assistant.stop')}</Button>
          ) : (
            <Button type="submit" icon={Pencil} disabled={!wish.trim()}>
              {t(result ? 'rewrite.again' : 'rewrite.ask')}
            </Button>
          )}
          {!result &&
            !running &&
            IDEAS.map((idea) => (
              <Button key={idea} kind="quiet" onClick={() => void state.ask(t(`rewrite.idea_${idea}`))}>
                {t(`rewrite.idea_${idea}`)}
              </Button>
            ))}
        </div>
      </form>
      {running && <Loading label={t('ai.thinking')} />}
      {diff && !diff.hunks.length && <p className={names.muted}>{t('rewrite.same')}</p>}
      {diff && diff.hunks.length > 0 && (
        <>
          <Claim>
            <p>{t('rewrite.not_saved')}</p>
          </Claim>
          <Diff diff={diff} />
        </>
      )}
    </Window>
  );
}
