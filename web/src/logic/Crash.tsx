import { Component, type ReactNode } from 'react';
import { ApiError } from '../api/client';
import type { InterfaceParts } from './Root';

/** Shows what went wrong instead of an empty window. */
export class Crash extends Component<
  { Problem: InterfaceParts['Problem']; children: ReactNode },
  { error: Error | null }
> {
  override state = { error: null as Error | null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  override render() {
    const { error } = this.state;
    const { Problem, children } = this.props;
    if (!error) return children;
    return <Problem error={new ApiError('crashed', String(error.stack ?? error))} onRetry={() => location.reload()} />;
  }
}
