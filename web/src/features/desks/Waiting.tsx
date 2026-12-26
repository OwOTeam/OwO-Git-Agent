import { useEffect, useRef } from 'react';
import { useKit } from '../../parts/kit';

/** Keeps the place of the solid view until it is loaded, and says so if it never comes. */
export function Waiting({ onMissing }: { onMissing?: () => void }) {
  const { Loading } = useKit();
  const tell = useRef(onMissing);
  tell.current = onMissing;
  const isMissing = onMissing !== undefined;
  useEffect(() => {
    if (isMissing) tell.current?.();
  }, [isMissing]);
  return (
    <div className="desks__wait">
      <Loading />
    </div>
  );
}
