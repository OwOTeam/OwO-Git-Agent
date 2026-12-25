import { useLayoutEffect, useMemo, useRef, type RefObject } from 'react';
import { useI18n } from '../../i18n';
import { isFlaw, type Flaw } from '../../lib/figures/flaw';
import type { Formula, FormulaJob } from '../../lib/figures/formula';
import { insideOf } from '../../lib/formulas';
import { later } from '../../lib/later';
import { useShell } from '../../logic/shell';
import { useNear } from '../../parts/useNear';
import { useFlawText } from './flawText';

type Typeset = typeof import('../../lib/figures/typeset');
let typeset: Typeset | undefined;

const WRITTEN = '[data-formula], pre > code[data-lang="math" i]';

interface Seed {
  job: FormulaJob;
  /** Where the formula goes. Until then its source stands there. */
  place: HTMLElement;
  source: Node[];
  /** Part of it is different in the other version. */
  changed: boolean;
}

function seedsIn(box: HTMLElement): Seed[] {
  return [...box.querySelectorAll<HTMLElement>(WRITTEN)].map((element) => {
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

/** Whether it was already said that formulas cannot be shown. Once is enough for a page full of them. */
let said = false;

/** For a part of the program that did not arrive, most likely because a newer version runs by now. */
function useSayMissing() {
  const { t } = useI18n();
  const { notify } = useShell();
  return () => {
    if (said) return;
    said = true;
    notify({
      tone: 'problem',
      title: t('figure.formula_missing'),
      action: { label: t('menu.reload'), run: () => location.reload() },
    });
  };
}

/** Draws the formulas of a text. They are part of it, so they stay in its lines. */
export function useFormulas(box: RefObject<HTMLElement | null>, part: DocumentFragment, wanted: boolean) {
  const flawText = useFlawText();
  const sayMissing = useSayMissing();
  const say = useRef({ flawText, sayMissing });
  say.current = { flawText, sayMissing };
  const some = useMemo(() => wanted && part.querySelector(WRITTEN) !== null, [part, wanted]);
  // The window itself has to make them, so only those that somebody may see soon.
  const near = useNear(box, !some);
  /** What stood there last. Whoever types sees it until the new one is ready. */
  const last = useRef<(Node | undefined)[]>([]);
  useLayoutEffect(() => {
    const area = box.current!;
    area.toggleAttribute('data-formulas', some);
    if (!some || !near) return;
    const seeds = seedsIn(area);
    const gone = new AbortController();
    const old = last.current;
    last.current = [];
    let taken = 0;

    /** A formula cannot be broken like a sentence. Then the text can be moved sideways, also with the keyboard. */
    const measure = () => {
      planned = 0;
      if (area.scrollWidth > area.clientWidth) area.tabIndex = 0;
      else area.removeAttribute('tabindex');
    };
    let planned = 0;
    /** Once for all that change together: it takes as long as the text is. */
    const planMeasure = () => (planned ||= requestAnimationFrame(measure));
    const note = (place: HTMLElement, flaw: Flaw) => {
      const text = document.createElement('span');
      text.className = 'figure-note';
      text.textContent = say.current.flawText('formula', flaw);
      place.after(' ', text);
    };
    const show = ({ place, source, job, changed }: Seed, at: number, { build, take }: Typeset, result: Formula | Flaw) => {
      place.replaceChildren(...source);
      if (isFlaw(result)) {
        if (result.reason === 'missing') return say.current.sayMissing();
        return note(place, result);
      }
      said = false;
      if (!take(result.size)) {
        // The rest of this text stays as it is written.
        gone.abort();
        for (const { place, source } of seeds.slice(at)) place.replaceChildren(...source);
        return note(place, { reason: 'many' });
      }
      taken += result.size;
      const math = build(result.piece);
      last.current[at] = math;
      place.replaceChildren(math);
      place.title = job.text;
      place.toggleAttribute('data-changed', changed);
    };
    const start = (loaded: Typeset) => {
      const put = (seed: Seed, at: number, result: Formula | Flaw) => {
        loaded.inTurns(isFlaw(result) ? 1 : result.size, gone.signal, () => {
          show(seed, at, loaded, result);
          planMeasure();
        });
      };
      seeds.forEach((seed, at) => {
        if (old[at]) seed.place.replaceChildren(old[at]);
        const found = loaded.known(seed.job);
        if (found) put(seed, at, found);
        else void loaded.draw(seed.job, gone.signal).then((result) => !gone.signal.aborted && put(seed, at, result));
      });
    };
    if (typeset) start(typeset);
    else {
      void later(() => import('../../lib/figures/typeset')).then(
        (loaded) => {
          typeset = loaded;
          if (!gone.signal.aborted) start(loaded);
        },
        // The source stays. Whatever is shown next asks again.
        () => gone.signal.aborted || say.current.sayMissing(),
      );
    }
    const watch = new ResizeObserver(planMeasure);
    watch.observe(area);
    return () => {
      gone.abort();
      watch.disconnect();
      cancelAnimationFrame(planned);
      typeset?.giveBack(taken);
    };
  }, [box, part, some, near]);
}
