import { RotateCcw, TriangleAlert } from 'lucide-react';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { Project, Rehearsal } from '../../api/types';
import { useI18n } from '../../i18n';
import { isMoving } from '../../lib/appearance';
import { places, play, type Places } from '../../lib/flip';
import { isStill, onlyRemote, outcome, total } from '../../lib/rehearsal';
import { useKit } from '../../parts/kit';
import { Stage } from './Stage';
import { MovedSubmodules, UnpushedSubmodules } from './SubmoduleFacts';
import './rehearsal.css';

/** Long enough to find one's way before something moves. */
const LOOK = 1200;

/** Whether there is something to look at. */
export const hasPictures = (rehearsal?: Rehearsal | null): boolean =>
  Boolean(rehearsal && !rehearsal.unknown && !isStill(rehearsal));

interface FactsProps {
  stashAction?: 'stash' | 'unstash';
  rehearsal: Rehearsal;
  /** Leaves out that nothing changes, because not everything can be drawn. */
  quiet?: boolean;
  /** A fetch sees what others have replaced on the remote, and keeps nothing of that. */
  fetches?: boolean;
  /** Where the user is asked. Then there is a way to what has to be done first. */
  project?: Project;
}

/** What it means in words. */
export function Facts({ rehearsal, project, stashAction, quiet = false, fetches = false }: FactsProps) {
  const { t } = useI18n();
  const { Note, names } = useKit();
  const { conflicts, fails, unknown, files, tags, after, submodules, unpushed } = rehearsal;
  const { gone, unstashed } = useMemo(() => outcome(rehearsal, stashAction), [rehearsal, stashAction]);
  const count = total(rehearsal.files_total, files);
  const deleted = total(rehearsal.deleted_total, files.filter((file) => file.kind === 'D'));
  const there = fetches ? onlyRemote(rehearsal, gone).length : 0;
  const here = gone.length - there;
  const named = (gone: boolean) => tags.filter((tag) => (tag.kind === 'D') === gone).map((tag) => tag.path);
  const [sent, taken] = [named(false), named(true)];
  const some = (names: string[]) => ({ count: names.length, names: names.slice(0, 5).join(', ') + (names.length > 5 ? ' …' : '') });
  const facts = [
    count > 0 && t('rehearse.files', { count }),
    deleted > 0 && t('rehearse.deleted', { count: deleted }),
    here > 0 && t('rehearse.gone', { count: here }),
    there > 0 && t('rehearse.gone_there', { count: there }),
    stashAction === 'stash' && !fails && !unknown && t('rehearse.stash_added'),
    unstashed && t('rehearse.stash_gone'),
    sent.length > 0 && t('rehearse.tags', some(sent)),
    taken.length > 0 && t('rehearse.tags_deleted', some(taken)),
    !quiet && !unknown && !fails && !files.length && !tags.length && !gone.length && isStill(rehearsal) && t('rehearse.nothing'),
  ].filter(Boolean);
  return (
    <>
      {unknown && <Note>{t(`rehearse.unknown_${unknown}`)}</Note>}
      {fails && (
        <Note>
          <strong>{t('rehearse.fails')}</strong> <span className={names.mono}>{fails.split('\n')[0]}</span>
        </Note>
      )}
      {conflicts.length > 0 && (
        <p className="rehearsal__alarm">
          <TriangleAlert size={16} aria-hidden />{' '}
          {t('rehearse.conflicts', { count: conflicts.length, files: conflicts.slice(0, 5).join(', '), branch: after.branch ?? '' })}
        </p>
      )}
      {facts.length > 0 && <p className={names.muted}>{facts.join(' · ')}</p>}
      <MovedSubmodules steps={submodules} />
      <UnpushedSubmodules unpushed={unpushed} project={project} />
    </>
  );
}

/** Both pictures, one after the other or side by side. See `hasPictures`. */
export function Pictures({ rehearsal, live }: { rehearsal: Rehearsal; live: boolean }) {
  const { t } = useI18n();
  const { IconButton, Views } = useKit();
  const { before, after } = rehearsal;
  const moves = isMoving();
  const [phase, setPhase] = useState<'before' | 'after'>('before');
  const stage = useRef<HTMLDivElement>(null);
  const old = useRef<Places | null>(null);
  const stop = useRef(() => {});
  const show = useCallback((next: 'before' | 'after') => {
    stop.current();
    if (stage.current) old.current = places(stage.current);
    setPhase(next);
  }, []);
  useLayoutEffect(() => {
    if (!stage.current || !old.current) return;
    stop.current = play(stage.current, old.current);
    old.current = null;
  }, [phase]);
  useEffect(() => () => stop.current(), []);
  // Plays once by itself, so that nobody has to look for a button.
  const [round, setRound] = useState(live ? 1 : 0);
  useEffect(() => {
    if (!moves || !round) return;
    show('before');
    const timer = setTimeout(() => show('after'), LOOK);
    return () => clearTimeout(timer);
  }, [moves, round, show]);

  const result = useMemo(() => outcome(rehearsal), [rehearsal]);
  const files = [before, after].some((picture) => picture.staged.length + picture.unstaged.length > 0);
  const touched = new Set([...result.gone, ...result.moved]);
  const fresh = new Set(after.dots.filter((dot) => dot.from || result.added.includes(dot.id)).map((dot) => dot.id));
  const target = after.head && fresh.has(after.head) ? after.head : undefined;
  const draw = (which: 'before' | 'after') => (
    <Stage
      ref={moves ? stage : undefined}
      picture={which === 'before' ? before : after}
      marked={which === 'before' ? touched : fresh}
      target={which === 'after' ? target : undefined}
      files={files}
      label={t(`rehearse.${which}`)}
    />
  );
  // Without movement, both are there to be compared.
  if (!moves) {
    return (
      <div className="rehearsal__both">
        {(['before', 'after'] as const).map((which) => (
          <section key={which}>
            <h3>{t(`rehearse.${which}`)}</h3>
            {draw(which)}
          </section>
        ))}
      </div>
    );
  }
  // Keeps the height, so that the buttons below stay where they are.
  const height = Math.max(before.dots.length, after.dots.length) * 32 + 44;
  return (
    <div className="rehearsal__play">
      <div className="rehearsal__bar">
        <Views
          label={t('rehearse.moment')}
          value={phase}
          options={(['before', 'after'] as const).map((id) => ({ id, label: t(`rehearse.${id}`) }))}
          onChange={(id) => {
            setRound(0);
            show(id as 'before' | 'after');
          }}
        />
        <IconButton icon={RotateCcw} label={t('rehearse.again')} onClick={() => setRound((count) => count + 1)} />
      </div>
      <div className="rehearsal__screen" style={{ minHeight: height }}>
        {draw(phase)}
      </div>
    </div>
  );
}
