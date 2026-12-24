import { createContext, useContext } from 'react';
import type { useAssistant } from '../logic/assistant';

interface Frame {
  assistant: ReturnType<typeof useAssistant>;
  /** The left side is a conversation at the moment. */
  asking: boolean;
  /** Shows the right side where only one side fits. */
  showRight: () => void;
}

const Context = createContext<Frame | null>(null);
export const FrameProvider = Context;

export function useFrame(): Frame {
  const frame = useContext(Context);
  if (!frame) throw new Error('FrameProvider is missing');
  return frame;
}
