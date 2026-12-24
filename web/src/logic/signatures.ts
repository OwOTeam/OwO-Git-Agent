import { useEffect, useMemo, useRef, useState } from 'react';
import { api } from '../api/client';
import type { Project, Signature, Verdict } from '../api/types';
import { markOf, type Mark } from '../lib/signature';

const PAGE = 100;

export interface Checked {
  signature: Signature;
  verdict?: Verdict;
  mark: Mark;
}

/**
 * Checks commits and tags after they are shown: that takes GnuPG a moment, and
 * GitHub longer. Without GitHub, what this computer found stands alone.
 */
export function useSignatures(project: Project, ids: string[]): Map<string, Checked> {
  const [signatures, setSignatures] = useState<Map<string, Signature>>(new Map());
  const [verdicts, setVerdicts] = useState<Map<string, Verdict>>(new Map());
  const asked = useRef(new Set<string>());
  const wanted = [...new Set(ids)].join(',');
  useEffect(() => {
    const missing = wanted.split(',').filter((id) => id && !asked.current.has(id));
    const load = async (page: string[]) => {
      const base = `/projects/${project.id}/signatures`;
      const found = await api.get<Signature[]>(base, { ids: page.join(',') });
      setSignatures((old) => new Map([...old, ...found.map((item) => [item.id, item] as const)]));
      const signed = found.filter((item) => item.state !== 'unsigned').map((item) => item.id);
      if (!signed.length) return;
      const answers = await api.get<Verdict[]>(`${base}/github`, { ids: signed.join(',') }).catch(() => []);
      setVerdicts((old) => new Map([...old, ...answers.map((item) => [item.id, item] as const)]));
    };
    // Nothing is cancelled when more ids come: an id always means the same
    // object, so a late answer is still right.
    for (let at = 0; at < missing.length; at += PAGE) {
      const page = missing.slice(at, at + PAGE);
      for (const id of page) asked.current.add(id);
      // Labels are an extra: without them the list is still complete.
      load(page).catch(() => page.forEach((id) => asked.current.delete(id)));
    }
  }, [project.id, wanted]);
  return useMemo(() => {
    const checked = new Map<string, Checked>();
    for (const [id, signature] of signatures) {
      const verdict = verdicts.get(id);
      checked.set(id, { signature, verdict, mark: markOf(signature, verdict) });
    }
    return checked;
  }, [signatures, verdicts]);
}
