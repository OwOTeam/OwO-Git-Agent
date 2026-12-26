import {
  ArrowDownToLine,
  ArrowUpFromLine,
  ChevronLeft,
  ChevronRight,
  Clock,
  Minus,
  RefreshCw,
  X,
  type LucideIcon,
} from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import type { Transfer } from '../../api/transfers';
import { useI18n } from '../../i18n';
import { useTopWindow } from '../../lib/windows';
import { hasSyncButton, isLate, partOf, reached, segmentAt } from '../../lib/transfers';
import type { Notice } from '../../logic/shell';
import { useTransfers } from '../../logic/transfers';
import { useTransferWords } from '../../logic/transferWords';
import { useKit } from '../../parts/kit';
import { Ring } from '../../parts/Ring';
import { Unfold } from '../../parts/Unfold';
import './transfer.css';

const ICONS: Record<Transfer['kind'], LucideIcon> = {
  push: ArrowUpFromLine,
  publish: ArrowUpFromLine,
  tag: ArrowUpFromLine,
  pull: ArrowDownToLine,
  wiki: ArrowDownToLine,
  fetch: RefreshCw,
  submodule: RefreshCw,
};

interface Looks {
  /** The box, as for messages. */
  className: string;
  picture: (icon: LucideIcon, late: boolean) => ReactNode;
}

/**
 * The messages with the card in its place among them: below those that were
 * there before it. So what comes later does not push it down while somebody
 * is about to press "Stop". Not above a window: messages go away soon, but the
 * card would lie on the buttons there for minutes. It comes back afterwards.
 */
export function useWithCard(notices: Notice[], draw: (notice: Notice) => ReactNode, looks: Looks): ReactNode[] {
  const { current, look } = useTransfers();
  const inWindow = useTopWindow() !== null;
  const shown = inWindow ? [] : current.filter((one) => !look(one));
  const place = useRef<number | null>(null);
  if (!shown.length) place.current = null;
  else place.current ??= notices.at(-1)?.id ?? 0;
  const after = place.current;
  if (after === null) return notices.map(draw);
  return [
    ...notices.filter(({ id }) => id <= after).map(draw),
    <TransferCard key="transfers" shown={shown} {...looks} />,
    ...notices.filter(({ id }) => id > after).map(draw),
  ];
}

/** Shows the card inside a window that stays open while the operation runs. */
export function WindowTransfer({ project, kind, busy }: { project: string; kind: Transfer['kind']; busy: boolean }) {
  const { current } = useTransfers();
  const one = busy && current.findLast((entry) => entry.project === project && entry.kind === kind);
  return (
    <Unfold>
      {one && (
        <TransferCard
          shown={[one]}
          className="transfer--in-window"
          picture={(Icon) => <span className="transfer__picture"><Icon size={18} aria-hidden /></span>}
          inWindow
        />
      )}
    </Unfold>
  );
}

function TransferCard({ shown, className, picture, inWindow = false }: Looks & { shown: Transfer[]; inWindow?: boolean }) {
  const { t } = useI18n();
  const { IconButton } = useKit();
  const { chosen, choose, called, takeCall, setLook, nameOf } = useTransfers();
  const words = useTransferWords();
  const box = useRef<HTMLElement>(null);
  // Only if somebody has opened it with a button: it must not take the focus by itself.
  useEffect(() => {
    if (!inWindow && takeCall()) box.current?.querySelector<HTMLElement>('button')?.focus();
  }, [called, inWindow, takeCall]);

  const several = shown.length > 1;
  const one = several ? shown.find(({ id }) => id === chosen) : shown[0];
  const late = one ? isLate(one) : false;
  const put = (look: 'small' | 'closed') => {
    const inside = box.current?.contains(document.activeElement);
    setLook(one ? [one] : shown, look);
    // The card is gone, and the button is what shows it now.
    if (inside) document.querySelector<HTMLElement>('[data-going]')?.focus();
  };
  return (
    <section ref={box} className={`${className} transfer ${late ? 'late' : ''}`} aria-label={t('transfer.card')}>
      <div className="transfer__head">
        {picture(one ? (late ? Clock : ICONS[one.kind]) : RefreshCw, late)}
        <div className="transfer__title">
          <p>{one ? words.title(one) : t('transfer.many', { count: shown.length })}</p>
          <p>{one ? words.about(one, nameOf(one.project)) : t('transfer.many_text')}</p>
        </div>
        {!inWindow && (
          <div className="transfer__tools">
            {several && one && <IconButton icon={ChevronLeft} label={t('transfer.back')} onClick={() => choose(null)} />}
            {(one ? hasSyncButton(one.kind) : shown.every(({ kind }) => hasSyncButton(kind))) &&
              <IconButton icon={Minus} label={t('transfer.small')} onClick={() => put('small')} />}
            <IconButton icon={X} label={t('transfer.hide')} onClick={() => put('closed')} />
          </div>
        )}
      </div>
      {/* Read aloud when it changes. The numbers would never stop. */}
      <p className="visually-hidden sr" role="status">
        {one ? words.aloud(one) : ''}
      </p>
      {one ? <Details one={one} /> : <Several shown={shown} onChoose={choose} />}
    </section>
  );
}

function Details({ one }: { one: Transfer }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { stop } = useTransfers();
  const words = useTransferWords();
  const [busy, setBusy] = useState(false);
  const late = isLate(one);
  const at = segmentAt(one);
  const largest = words.largest(one);
  const load = words.load(one);
  const hint = words.hint(one);
  const showStop = one.can_stop || one.stopping || hasSyncButton(one.kind);
  return (
    <>
      <ol className="transfer__steps">
        {words.parts(one).map((name, index) => (
          <li
            key={name}
            className={index < at ? 'done' : index === at ? 'now' : undefined}
            aria-current={index === at ? 'step' : undefined}
          >
            <progress max={1} value={index < at ? 1 : index === at ? partOf(one) : 0} aria-hidden="true" />
            <span>{name}</span>
          </li>
        ))}
      </ol>
      {late ? (
        <p>{t('transfer.late_text')}</p>
      ) : (
        words.moved(one) && (
          <div className="transfer__figures">
            <strong>{words.moved(one)}</strong>
            <span>{words.rate(one)}</span>
          </div>
        )
      )}
      {!late && load && (
        <div className="transfer__why">
          <p>{load}</p>
          {largest && <p title={largest.path}>{largest.words}</p>}
        </div>
      )}
      <div className="transfer__foot">
        <small>{hint}</small>
        {showStop && (
          <Button
            kind={late || !hasSyncButton(one.kind) ? 'caution' : undefined}
            busy={busy || one.stopping}
            disabled={!one.can_stop}
            onClick={() => {
              setBusy(true);
              void stop(one).finally(() => setBusy(false));
            }}
          >
            {words.stop(one)}
          </Button>
        )}
      </div>
    </>
  );
}

function Several({ shown, onChoose }: { shown: Transfer[]; onChoose: (id: number) => void }) {
  const { nameOf } = useTransfers();
  const words = useTransferWords();
  /** Two of one project look the same without that. */
  const twice = (one: Transfer) => shown.filter(({ project }) => project === one.project).length > 1;
  return (
    <ul className="transfer__list">
      {shown.map((one) => (
        <li key={one.id}>
          <button type="button" onClick={() => onChoose(one.id)}>
            <Ring {...reached(one)} />
            <span>
              <b>{nameOf(one.project)}</b>
              <small>{twice(one) ? `${words.operation(one)} · ${words.title(one)}` : words.title(one)}</small>
            </span>
            <small className="transfer__amount">
              {words.figures(one).map((line) => (
                <span key={line}>{line}</span>
              ))}
            </small>
            <ChevronRight size={16} aria-hidden />
          </button>
        </li>
      ))}
    </ul>
  );
}
