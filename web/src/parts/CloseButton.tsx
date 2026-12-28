import { X } from 'lucide-react';
import { useI18n } from '../i18n';
import { usePress } from './usePress';

interface Props {
  onClick: () => void;
  /** A file name or the action of dismissing a message. */
  label?: string;
  className?: string;
}

/** Only a window's own close button reserves space above messages. */
export function CloseButton({ onClick, label, className }: Props) {
  const { t } = useI18n();
  const name = label ?? t('common.close');
  const press = usePress({ onClick });
  return (
    <button
      type="button"
      className={className ? `close-button ${className}` : 'close-button'}
      data-close={label ? undefined : true}
      aria-label={name}
      title={name}
      {...press}
    >
      <X size={18} aria-hidden />
    </button>
  );
}
