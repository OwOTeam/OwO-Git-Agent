import { Copy } from 'lucide-react';
import { useCopy } from '../logic/copy';
import { useKit } from '../parts/kit';
import { Command } from './code';

interface Props {
  text: string;
  /** The name of the button. */
  label: string;
  copied?: string;
  /** For a shell, and not an address. */
  command?: boolean;
}

/** An address, a folder or a command, to read and to copy. */
export function Address({ text, label, copied = text, command = false }: Props) {
  const { IconButton } = useKit();
  const copy = useCopy();
  return (
    <div className="address">
      <span>{command ? <Command text={text} /> : text}</span>
      <IconButton icon={Copy} label={label} onClick={() => void copy(copied)} />
    </div>
  );
}
