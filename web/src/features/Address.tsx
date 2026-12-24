import { Copy } from 'lucide-react';
import { useCopy } from '../logic/copy';
import { useKit } from '../parts/kit';

/** An address or a folder, to read and to copy. `label` names the button. */
export function Address({ text, label, copied = text }: { text: string; label: string; copied?: string }) {
  const { IconButton } = useKit();
  const copy = useCopy();
  return (
    <div className="address">
      <span>{text}</span>
      <IconButton icon={Copy} label={label} onClick={() => void copy(copied)} />
    </div>
  );
}
