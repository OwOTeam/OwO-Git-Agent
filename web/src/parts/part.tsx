import { Component, createElement, lazy, Suspense, useState, type ComponentType, type ReactNode } from 'react';
import { ApiError } from '../api/client';
import { later } from '../lib/later';
import { useKit } from './kit';

interface Props {
  children: ReactNode;
  /** What is shown for a part that did not arrive. */
  instead: (error: ApiError) => ReactNode;
  onMissing: () => void;
}

class Missing extends Component<Props, { error: Error | null }> {
  override state = { error: null as Error | null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  override componentDidCatch() {
    this.props.onMissing();
  }

  override render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    if (error instanceof ApiError && error.code === 'part_missing') return this.props.instead(error);
    // A mistake in the part itself. `Crash` is there for those.
    throw error;
  }
}

/**
 * A large part of the program that is loaded when it is needed. If that does
 * not work, only its place says so, and nothing typed elsewhere is lost.
 * `plain` is shown in its place until it is there, and also if it never comes;
 * then it gets the reason, too.
 */
export function part<Values extends object>(
  load: () => Promise<{ default: ComponentType<Values> }>,
  plain?: (values: Values, error?: ApiError) => ReactNode,
): ComponentType<Values> {
  const begin = () => lazy(() => later(load)) as unknown as ComponentType<Values>;
  // React keeps a failure for good, so another try needs a new one.
  let loaded = begin();
  return function Part(values: Values) {
    const { Loading, Problem } = useKit();
    const [round, setRound] = useState(0);
    const instead = (error: ApiError) => plain?.(values, error) ?? <Problem error={error} onRetry={() => setRound(round + 1)} />;
    return (
      <Missing key={round} instead={instead} onMissing={() => (loaded = begin())}>
        <Suspense fallback={plain?.(values) ?? <Loading />}>{createElement(loaded, values)}</Suspense>
      </Missing>
    );
  };
}
