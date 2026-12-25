import { useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { createPortal } from 'react-dom';
import { useI18n } from '../../i18n';
import type { FormulaJob } from '../../lib/figures/formula';
import { isFlaw, type Flaw } from '../../lib/figures/flaw';
import type { Piece } from '../../lib/figures/mathml';
import { insideOf } from '../../lib/formulas';
import { later } from '../../lib/later';
import { part as loadedPart } from '../../parts/part';

type Typeset = typeof import('../../lib/figures/typeset');
let typeset: Typeset | undefined;

const Drawing = loadedPart(() => import('./Drawing'));

/** Says in one sentence what is wrong with a formula or a diagram, and where. */
export function useFlawText() {
  const { t } = useI18n();
  return (what: 'formula' | 'diagram', { reason, line = 0, near = '' }: Flaw) => {
    const known = reason !== 'wrong' || near ? reason : line ? 'line' : 'failed';
    return t(`figure.${what}_${known}`, { line, near });
  };
}

interface Seed {
  job: FormulaJob;
  /** Where the formula goes. Until then its source stands there. */
  place: HTMLElement;
  source: Node[];
  /** Part of it is different in the other version. */
  changed: boolean;
}

function seedsIn(box: HTMLElement): Seed[] {
  return [...box.querySelectorAll<HTMLElement>('[data-formula], pre > code[data-lang="math" i]')].map((element) => {
    const written = element.textContent ?? '';
    const inText = element.dataset.formula !== undefined;
    let place = element;
    if (!inText) {
      // A block of code. Its formula is no code any more.
      place = document.createElement('div');
      place.dataset.formula = 'alone';
      element.parentElement!.replaceWith(place);
      place.append(element.parentElement!);
    }
    return {
      job: { text: inText ? insideOf(written) : written.trim(), alone: place.dataset.formula !== 'line' },
      place,
      source: [...place.childNodes],
      changed: element.querySelector('mark') !== null,
    };
  });
}

/** Draws the formulas of a text. They are part of it, so they stay in its lines. */
function useFormulas(box: RefObject<HTMLElement | null>, part: DocumentFragment, wanted: boolean) {
  const flawText = useFlawText();
  const say = useRef(flawText);
  say.current = flawText;
  /** What stood there last. Whoever types sees it until the new one is ready. */
  const last = useRef<(Node | undefined)[]>([]);
  useLayoutEffect(() => {
    const area = box.current!;
    const seeds = wanted ? seedsIn(area) : [];
    area.toggleAttribute('data-formulas', seeds.length > 0);
    if (!seeds.length) return;
    const gone = new AbortController();
    const old = last.current;
    last.current = [];

    /** A formula cannot be broken like a sentence. Then the text can be moved sideways, also with the keyboard. */
    const measure = () => {
      if (area.scrollWidth > area.clientWidth) area.tabIndex = 0;
      else area.removeAttribute('tabindex');
    };
    const show = (seed: Seed, at: number, { build }: Typeset, result: Piece | Flaw) => {
      const { place, source, job } = seed;
      place.replaceChildren(...source);
      if (isFlaw(result)) {
        const note = document.createElement('span');
        note.className = 'figure-note';
        note.textContent = say.current('formula', result);
        place.after(' ', note);
        return;
      }
      const math = build(result);
      last.current[at] = math;
      place.replaceChildren(math);
      place.title = job.text;
      place.toggleAttribute('data-changed', seed.changed);
    };
    const start = (loaded: Typeset) => {
      seeds.forEach((seed, at) => {
        const found = loaded.known(seed.job);
        if (found) return show(seed, at, loaded, found);
        if (old[at]) seed.place.replaceChildren(old[at]);
        void loaded.draw(seed.job, gone.signal).then((result) => {
          if (gone.signal.aborted) return;
          show(seed, at, loaded, result);
          measure();
        });
      });
      measure();
    };
    if (typeset) start(typeset);
    else {
      void later(() => import('../../lib/figures/typeset')).then(
        (loaded) => {
          typeset = loaded;
          if (!gone.signal.aborted) start(loaded);
        },
        // The source stays. Whatever is shown next asks again.
        () => undefined,
      );
    }
    const watch = new ResizeObserver(measure);
    watch.observe(area);
    return () => {
      gone.abort();
      watch.disconnect();
    };
  }, [box, part, wanted]);
}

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
