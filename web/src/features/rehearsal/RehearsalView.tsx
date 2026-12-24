import { Check, RotateCcw, TriangleAlert, X } from 'lucide-react';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { GitOperation, Rehearsal } from '../../api/types';
import { useI18n } from '../../i18n';
import { isMoving } from '../../lib/appearance';
import { places, play, type Places } from '../../lib/flip';
import { isStill, outcome } from '../../lib/rehearsal';
import { useKit } from '../../parts/kit';
import { Stage } from './Stage';
import '../tasks/tasks.css';
import './rehearsal.css';

/** Long enough to find one's way before something moves. */
const LOOK = 1200;

interface Props {
  step: {
    id: string;
    operation: GitOperation;
    command: string;
    /** Null if the user does not want to see it. */
    rehearsal: Rehearsal | null;
    allowed: boolean | null;
  };
  agent: string;
  busy: string | null;
  onAnswer: (allow: boolean) => void;
}

/** What a Git command of an agent will do, and the decision about it. */
export function RehearsalView({ step, agent, busy, onAnswer }: Props) {
  const { t } = useI18n();
  const { Button, Disclose, names } = useKit();
  const { rehearsal, allowed, operation, command } = step;
  const open = allowed === null;
  const title = t(open ? 'rehearse.wants' : allowed ? 'rehearse.done' : 'rehearse.refused', {
    agent,
    operation: t(`operation_kind.${operation}`),
  });
  const body = (
    <>
      <pre className={names.raw}>{command}</pre>
      {rehearsal && <Facts rehearsal={rehearsal} />}
      {rehearsal && !rehearsal.unknown && !isStill(rehearsal) && <Pictures rehearsal={rehearsal} live={open} />}
    </>
  );
  // What is decided is only of interest if somebody wants to look it up.
  if (!open) return <Disclose summary={title}>{body}</Disclose>;
  return (
    <div className="task__request rehearsal" role="alert">
      <p>
        <strong>{title}</strong>
      </p>
      {body}
      <div className={names.row}>
        <Button kind="primary" icon={Check} busy={busy === `${step.id} true`} onClick={() => onAnswer(true)}>
          {t('rehearse.go')}
        </Button>
        <Button icon={X} busy={busy === `${step.id} false`} onClick={() => onAnswer(false)}>
          {t('rehearse.leave')}
        </Button>
      </div>
    </div>
  );
}

function Facts({ rehearsal }: { rehearsal: Rehearsal }) {
  const { t } = useI18n();
  const { Note, names } = useKit();
  const { conflicts, fails, unknown, files, after } = rehearsal;
  const { gone } = useMemo(() => outcome(rehearsal), [rehearsal]);
  const deleted = files.filter((file) => file.kind === 'D').length;
  const facts = [
    files.length > 0 && t('rehearse.files', { count: files.length }),
    deleted > 0 && t('rehearse.deleted', { count: deleted }),
    gone.length > 0 && t('rehearse.gone', { count: gone.length }),
    !unknown && !fails && !files.length && !gone.length && isStill(rehearsal) && t('rehearse.nothing'),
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
        <p className="rehearsal__conflict">
          <TriangleAlert size={16} aria-hidden />{' '}
          {t('rehearse.conflicts', { count: conflicts.length, files: conflicts.slice(0, 5).join(', '), branch: after.branch ?? '' })}
        </p>
      )}
      {facts.length > 0 && <p className={names.muted}>{facts.join(' · ')}</p>}
    </>
  );
}

function Pictures({ rehearsal, live }: { rehearsal: Rehearsal; live: boolean }) {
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
