import { CodeText } from '../code';
import type { WorkActor } from '../../api/types';
import { useOutcome, type Came } from '../../logic/outcome';
import { useKit } from '../../parts/kit';
import { outcomeLook } from '../../parts/results';
import { Tip } from './Tip';
import './talks.css';

const Label = ({ came: { how, label, waits } }: { came: Came }) => {
  const { Tag } = useKit();
  return <Tag {...outcomeLook(how, waits)}>{label}</Tag>;
};

interface Props {
  actor: WorkActor;
  /** What the button of its row is described by (`describedBy`). Without one, `Reason` has to explain it. */
  id?: string;
  /** The row has a line for the reason, so it is not read aloud twice. */
  roomy?: boolean;
}

/** Whether somebody is at work, or how the last turn came out. Its desk says the same. */
export function Presence({ actor, id, roomy }: Props) {
  const came = useOutcome()(actor);
  const label = <Label came={came} />;
  const tip = [came.why, came.hint].filter(Boolean).join(' · ');
  if (!id) {
    if (!came.hint) return label;
    return (
      <Tip text={came.hint}>
        {label}
        <span className="tip__aloud"> {came.hint}</span>
      </Tip>
    );
  }
  if (!tip) {
    return (
      <span id={id} className="tip-label">
        {label}
      </span>
    );
  }
  const aloud = roomy && came.hasNews ? came.hint : tip;
  return (
    <Tip id={id} text={tip}>
      {label}
      {aloud && <span className="tip__aloud"> <CodeText text={aloud} inline /></span>}
    </Tip>
  );
}

/** For the button of a row with `Presence` and perhaps `Reason`, which have the same id. */
export const describedBy = (id: string) => `${id} ${id}why`;

/** The question or what went wrong, where there is room for it. `full` also says what any other label means. */
export function Reason({ actor, id, full }: { actor: WorkActor; id?: string; full?: boolean }) {
  const { why, hasNews } = useOutcome()(actor);
  if (!why || !(full || hasNews)) return null;
  return (
    <span className="actor__why" id={id && `${id}why`} data-full={full || undefined}>
      <CodeText text={why} inline={!full} />
    </span>
  );
}
