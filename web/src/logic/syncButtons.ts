import type { SyncKind } from '../api/transfers';
import type { Project, Status } from '../api/types';
import { useI18n } from '../i18n';
import { reached, type Reached } from '../lib/transfers';
import { useTransfers } from './transfers';
import { useTransferWords } from './transferWords';

interface Actions {
  data: Status | undefined;
  busy: string | null;
  reasons: Record<SyncKind, string | undefined>;
  run: Record<SyncKind, () => void>;
}

export interface SyncButton {
  label: string;
  busy: boolean;
  disabledReason?: string;
  /** While it goes on, also if another window has started it. Then a click opens the card. */
  ring?: Reached;
  title?: string;
  /** For the focus, when the card is gone. */
  going?: '';
  onClick: () => void;
}

/** The buttons for fetching, pulling and pushing, in both interfaces. */
export function useSyncButtons(project: Project, { data, busy, reasons, run }: Actions): Record<SyncKind, SyncButton> {
  const { t } = useI18n();
  const words = useTransferWords();
  const { current, look, open } = useTransfers();
  const button = (kind: SyncKind, count = 0): SyncButton => {
    const name = t(`sync.${kind}`);
    // Two of them can go on at once, for example if all projects are being fetched.
    const going = current.findLast((one) => one.project === project.id && one.kind === kind);
    if (!going) {
      return {
        label: count ? `${name} ${count}` : name,
        busy: busy === kind,
        disabledReason: reasons[kind],
        onClick: run[kind],
      };
    }
    const amount = look(going) === 'small' ? words.amount(going) : null;
    const title = [name, amount, t('transfer.show')].filter(Boolean).join(' · ');
    return {
      label: amount ?? name,
      busy: false,
      ring: reached(going),
      title,
      going: '',
      onClick: () => open(going),
    };
  };
  return { fetch: button('fetch'), pull: button('pull', data?.behind), push: button('push', data?.ahead) };
}
