import { useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { ChatContextLimit, ModelChoice, Project } from '../api/types';
import { useAction } from './shell';

const UNKNOWN: ChatContextLimit = { limit: null, source: 'unknown' };

/** One lookup for the selected model, shared by the composer and history. */
export function useChatContextLimit(project: Project, selection: ModelChoice | null, shown: boolean, saved: number) {
  const { busy, run } = useAction();
  const { provider, model } = selection ?? {};
  const path = `/projects/${project.id}/chat-context-limit`;
  const key = provider && model ? JSON.stringify([path, project.ai_policy, provider, model]) : null;
  const [found, setFound] = useState<{ key: string; value: ChatContextLimit }>();
  const active = useRef(key);
  active.current = key;
  const reading = useRef<AbortController | null>(null);
  const writing = useRef(false);

  useEffect(() => {
    if (!shown || !key) return;
    const request = new AbortController();
    reading.current = request;
    const finish = (value: ChatContextLimit) => {
      if (!request.signal.aborted && active.current === key) setFound({ key, value });
    };
    void api.get<ChatContextLimit>(path, { provider, model }, undefined, request.signal).then(finish, () => finish(UNKNOWN));
    return () => request.abort();
  }, [key, model, path, provider, saved, shown]);

  const save = async (limit: number | null) => {
    if (!key || writing.current) return false;
    writing.current = true;
    try {
      return await run('chat-context-limit', async () => {
        const value = await api.put<ChatContextLimit>(path, { provider, model, limit });
        if (active.current !== key) return;
        // A lookup begun before the write may still carry the previous limit.
        reading.current?.abort();
        setFound({ key, value });
      });
    } finally {
      writing.current = false;
    }
  };
  return { ...(found?.key === key ? found.value : UNKNOWN), busy: busy !== null, save };
}
