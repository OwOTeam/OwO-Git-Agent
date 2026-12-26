import { Component, createRef, type HTMLAttributes, type RefObject } from 'react';
import { isMoving } from '../lib/appearance';
import { mayGlide } from '../lib/byHand';
import { glide, hasMoved, hasOthers, isExpected, leave, REST, rowsNow, type Rows } from '../lib/flip';
import './moves.css';

interface Props extends HTMLAttributes<HTMLElement> {
  as?: 'ul' | 'ol' | 'div' | 'section';
  /** For whoever needs the element of the list. */
  box?: RefObject<HTMLElement | null>;
  /** Rows can go from one list to another of the same name, if they have the same `data-key` in both. */
  flock?: string;
  /** Also when something comes or goes by itself. Only for messages. */
  always?: boolean;
  /** Puts new rows in their places, where the browser does not do that alone. */
  arrange?: () => void;
}

/**
 * A list whose rows slide to their new places when a click adds, removes or
 * moves one of them: `<Gliding className="rows">` instead of `<ul>`. A class,
 * because only those see the page just before it changes.
 */
export class Gliding extends Component<Props> {
  own = createRef<HTMLElement>();
  now = REST;

  /** The list, if its rows may move at this moment. */
  get list(): HTMLElement | null {
    if (!(this.props.always ? isMoving() : mayGlide())) return null;
    const list = (this.props.box ?? this.own).current;
    // The films of the guide move the same rows by themselves.
    return list?.closest('.film-moving') ? null : list;
  }

  override getSnapshotBeforeUpdate(): Rows | null {
    const before = this.list && rowsNow(this.list);
    // Another list of the flock may get one of these rows in the same moment.
    if (before && this.props.flock) leave(this.props.flock, before);
    return before;
  }

  override componentDidMount() {
    const { flock, arrange } = this.props;
    // The first row of a list, which has just been in another one
    if (!flock || !isExpected(flock) || !this.list) return;
    arrange?.();
    this.now = glide(this.list, null, flock);
  }

  override componentDidUpdate(_: Props, __: unknown, before: Rows | null) {
    const { list } = this;
    if (!before || !list) return;
    const { flock, arrange } = this.props;
    if (!hasOthers(list, before)) {
      // Nothing came or went, so what is on its way may arrive.
      if (this.now.isOn()) return;
      arrange?.();
      if (!hasMoved(list, before)) return;
    }
    this.now.end();
    arrange?.();
    this.now = glide(list, before, flock);
  }

  override componentWillUnmount() {
    const { flock } = this.props;
    const before = flock && this.list ? rowsNow(this.list) : null;
    if (before) leave(flock!, before);
    this.now.end();
  }

  override render() {
    const { as: List = 'ul', box, flock: _, always: __, arrange: ___, ...rest } = this.props;
    // Every one of these lists is an `HTMLElement`, and nobody needs more of it.
    return <List ref={(box ?? this.own) as RefObject<never>} {...rest} />;
  }
}
