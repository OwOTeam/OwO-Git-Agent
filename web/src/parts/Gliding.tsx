import { Children, Component, createRef, isValidElement, type HTMLAttributes, type ReactNode, type RefObject } from 'react';
import { isMoving } from '../lib/appearance';
import { mayGlide } from '../lib/byHand';
import { glide, isExpected, leave, rowsNow, type Rows } from '../lib/flip';
import './moves.css';

interface Props extends HTMLAttributes<HTMLElement> {
  as?: 'ul' | 'ol' | 'div' | 'section';
  /** For whoever needs the element of the list. */
  box?: RefObject<HTMLElement | null>;
  /** Also when something comes or goes by itself. Only for messages. */
  always?: boolean;
  /** Rows can go from one list to another of the same name, if they have the same `data-key` in both. */
  flock?: string;
  /** Puts new rows in their places, where the browser does not do that alone. */
  arrange?: () => void;
}

/** The keys of the rows, in their order. */
const orderOf = (children: ReactNode) => Children.toArray(children).map((row) => (isValidElement(row) ? row.key : '')).join('\n');

/**
 * A list whose rows slide to their new places when a click adds, removes or
 * moves one of them: `<Gliding className="rows">` instead of `<ul>`. A class,
 * because only those see the page just before it changes.
 */
export class Gliding extends Component<Props> {
  own = createRef<HTMLElement>();
  end = () => {};

  get isMoving() {
    return this.props.always ? isMoving() : mayGlide();
  }

  get list(): HTMLElement | null {
    const list = (this.props.box ?? this.own).current;
    // The films of the guide move the same rows by themselves.
    return list?.closest('.film-moving') ? null : list;
  }

  override getSnapshotBeforeUpdate(last: Props): Rows | null {
    if (!this.isMoving || orderOf(last.children) === orderOf(this.props.children)) return null;
    const before = this.list && rowsNow(this.list);
    if (before && this.props.flock) leave(this.props.flock, before);
    return before;
  }

  override componentDidMount() {
    const { flock } = this.props;
    // The first row of a list, which has just been in another one
    if (this.list && flock && isExpected(flock) && mayGlide()) {
      this.props.arrange?.();
      this.end = glide(this.list, null, flock);
    }
  }

  override componentDidUpdate(_: Props, __: unknown, before: Rows | null) {
    if (!before || !this.list) return;
    this.end();
    this.props.arrange?.();
    this.end = glide(this.list, before, this.props.flock);
  }

  override componentWillUnmount() {
    const { flock } = this.props;
    const before = flock && mayGlide() && this.list ? rowsNow(this.list) : null;
    if (before) leave(flock!, before);
    this.end();
  }

  override render() {
    const { as: List = 'ul', box, flock: _, always: __, arrange: ___, ...rest } = this.props;
    // Every one of these lists is an `HTMLElement`, and nobody needs more of it.
    return <List ref={(box ?? this.own) as RefObject<never>} {...rest} />;
  }
}
