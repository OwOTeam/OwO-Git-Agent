import { useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { createPortal } from 'react-dom';
import { part as loadedPart } from '../../parts/part';
import { useFormulas } from './useFormulas';

const Drawing = loadedPart(() => import('./Drawing'));

interface Place {
  host: HTMLElement;
  text: string;
  /** The block of code it was written as. */
  source: HTMLElement;
}

/** Puts diagrams where their source stands. The places stay the same while somebody types. */
function useDiagrams(box: RefObject<HTMLElement | null>, part: DocumentFragment, wanted: boolean, changed: boolean): ReactNode {
  const hosts = useRef<HTMLElement[]>([]);
  const [places, setPlaces] = useState<Place[]>([]);
  useLayoutEffect(() => {
    const written = wanted ? [...box.current!.querySelectorAll<HTMLElement>('pre > code[data-lang="mermaid" i]')] : [];
    const found = written
      .filter((code) => code.textContent?.trim())
      .map((code, at) => {
        const host = (hosts.current[at] ??= document.createElement('div'));
        const source = code.parentElement!;
        source.replaceWith(host);
        return { host, text: code.textContent!, source };
      });
    setPlaces((before) => (found.length || before.length ? found : before));
  }, [box, part, wanted]);
  return places.map(({ host, text, source }, at) => createPortal(<Drawing {...{ text, source, changed }} />, host, String(at)));
}

/**
 * Shows the formulas and diagrams of a text that `part` was just put into
 * `box`. Only for texts of a project; elsewhere their source stays.
 */
export function useFigures(box: RefObject<HTMLElement | null>, part: DocumentFragment, wanted = false, changed = false): ReactNode {
  useFormulas(box, part, wanted);
  return useDiagrams(box, part, wanted, changed);
}

/** Runs something when the colours of the interface change. */
export function useColourChange(run: () => void) {
  const now = useRef(run);
  now.current = run;
  useEffect(() => {
    const changed = () => now.current();
    const themes = new MutationObserver(changed);
    themes.observe(document.documentElement, { attributeFilter: ['data-theme'] });
    const contrast = matchMedia('(prefers-contrast: more)');
    contrast.addEventListener('change', changed);
    return () => {
      themes.disconnect();
      contrast.removeEventListener('change', changed);
    };
  }, []);
}
