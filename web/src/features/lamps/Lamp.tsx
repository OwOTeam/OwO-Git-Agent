import { CircleQuestionMark, Clock } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import type { Light } from '../../api/follow';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useLamp, useLampSign, useLampsMove, useLampWords } from '../../logic/lamps';
import './lamps.css';

/** Two lamps that take turns, or `isOne` that breathes. What does not move has a shape of its own. */
function LampLight({ light, isOne }: { light: Light; isOne?: boolean }) {
  if (light !== 'works') {
    const Icon = light === 'waits' ? CircleQuestionMark : Clock;
    return <Icon className="lamp-mark" data-light={light} size={16} strokeWidth={2.6} aria-hidden />;
  }
  return (
    <span className="lamp-dots" data-one={isOne || undefined} aria-hidden>
      <i />
      {!isOne && <i />}
    </span>
  );
}

/** A lamp that goes out would take the focus with it. The row it belongs to is still there. */
const passFocusOn = (lamp: HTMLButtonElement) => () => {
  if (document.activeElement === lamp) lamp.parentElement?.querySelector('button')?.focus({ preventScroll: true });
};

interface LampProps {
  project: Project;
  /** In the narrow rail, below a picture without words. */
  isRail?: boolean;
  onOpen: (project: Project) => void;
}

/**
 * Below the picture of a project, in the place that is empty otherwise. It
 * lies on top of the row and not in it: a button cannot contain another one.
 */
export function Lamp({ project, isRail, onOpen }: LampProps) {
  const { t } = useI18n();
  const lamp = useLamp(project.id);
  const words = useLampWords();
  // The minutes grow without any news, so they are counted when somebody looks.
  const [, look] = useState(0);
  const lookAgain = () => look((times) => times + 1);
  if (!lamp) return null;
  return (
    <button
      ref={passFocusOn}
      type="button"
      className="lamp"
      data-rail={isRail || undefined}
      // The name stays the same from step to step, so nothing is read out in between.
      aria-label={t(`lamps.open_${lamp.light}`, { project: project.name })}
      title={words(lamp)}
      onPointerEnter={lookAgain}
      onFocus={lookAgain}
      onClick={() => onOpen(project)}
    >
      <LampLight light={lamp.light} isOne={isRail} />
    </button>
  );
}

/** The line of the branch. If the lamps stand still, a word at its end says what they mean. */
export function LampLine({ project, children }: { project: Project; children: ReactNode }) {
  const { t } = useI18n();
  const lamp = useLamp(project.id);
  const moves = useLampsMove();
  if (moves || lamp?.light !== 'works') return children;
  return (
    <span className="lamp-line">
      {children}
      <b>{t('lamps.works')}</b>
    </span>
  );
}

/** At the title of a group that is folded up: what its projects would show, and how many of them. */
export function GroupLamp({ projects }: { projects: Project[] }) {
  const { t } = useI18n();
  const sign = useLampSign(projects);
  if (!sign) return null;
  const { light, count, lines } = sign;
  return (
    <b className="lamp-group" title={lines.join('\n')}>
      <LampLight light={light} />
      <span aria-hidden>{count}</span>
      <span className="visually-hidden sr">{t(`lamps.group_${light}`, { count })}</span>
    </b>
  );
}

/** On the button that brings the list of projects back. Its words belong to the name of the button. */
export function CornerLamp({ light }: { light: Light }) {
  return (
    <span className="lamp-corner">
      <LampLight light={light} isOne />
    </span>
  );
}
