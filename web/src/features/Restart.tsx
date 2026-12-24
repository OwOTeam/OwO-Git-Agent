import { LoaderCircle } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useI18n } from '../i18n';
import { useUpdate } from '../logic/update';

/** Longer than it takes to start a version, find out that it fails, and go back. */
const SLOW = 90_000;

/** Lies over the page while the program behind it is replaced. */
export function Restart() {
  const { update } = useUpdate();
  if (update?.progress?.stage !== 'restarting') return null;
  return <Cover version={update.found?.version ?? ''} />;
}

function Cover({ version }: { version: string }) {
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    dialog.current?.showModal();
    const timer = setTimeout(() => setSlow(true), SLOW);
    return () => clearTimeout(timer);
  }, []);
  return (
    <dialog
      ref={dialog}
      className="restart"
      aria-labelledby="restart-title"
      // There is nothing behind it that would answer.
      onCancel={(event) => event.preventDefault()}
    >
      <LoaderCircle size={28} className="spin" aria-hidden />
      <strong id="restart-title">{t('update.restarting', { version })}</strong>
      <span role="status">{t(slow ? 'update.restarting_slow' : 'update.restarting_text')}</span>
    </dialog>
  );
}
