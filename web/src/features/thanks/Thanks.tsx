import { useLayoutEffect, useRef } from 'react';
import { useI18n } from '../../i18n';
import { say } from '../../lib/say';
import { listIsOpen, showOnTop } from '../../lib/windows';
import { isWriting } from '../../lib/writing';
import { useThanks, type Playing } from '../../logic/thanks';
import { Owl } from './Owl';
import { play } from './play';
import './thanks.css';

/** The owl that says thank you for a star. It lies above every window, and in nobody's way. */
export function Thanks() {
  const { playing, end } = useThanks();
  return playing && <Show key={playing.id} {...playing} onEnd={end} />;
}

function Show({ from, number, onEnd }: Playing & { onEnd: () => void }) {
  const { t, number: write } = useI18n();
  const stage = useRef<HTMLDivElement>(null);
  const which = number === null ? t('star.owl_glad') : t('star.owl_number', { number: write(number) });
  const spoken = number === null ? t('star.thanks') : `${t('star.thanks')} ${which}`;

  useLayoutEffect(() => {
    showOnTop(stage.current);
    const stop = play(stage.current!, from, onEnd);
    const hush = say(spoken);
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.isComposing || listIsOpen()) return;
      onEnd();
      // Elsewhere it would also close the window behind the owl. Whoever writes means the text.
      if (isWriting()) return;
      event.preventDefault();
      event.stopImmediatePropagation();
    };
    addEventListener('keydown', onKey, true);
    return () => {
      removeEventListener('keydown', onKey, true);
      hush();
      stop();
    };
    // Once: neither a new language nor anything else begins it again.
  }, []);

  return (
    <div ref={stage} popover="manual" className="thanks" aria-hidden="true">
      <Owl />
      <div className="thanks-words" data-part="words">
        <strong>{t('star.owl')}</strong>
        <span>{which}</span>
      </div>
    </div>
  );
}
