import { FolderOpen } from 'lucide-react';
import type { InputHTMLAttributes } from 'react';
import { useI18n } from '../i18n';
import { desktop } from '../lib/desktop';
import { useAction } from '../logic/shell';
import { useKit } from '../parts/kit';

interface Props extends Omit<InputHTMLAttributes<HTMLInputElement>, 'onChange'> {
  value: string;
  onText: (text: string) => void;
  /** With the folder that was picked. Without this, it only goes into the field. */
  onPick?: (path: string) => void;
}

/**
 * The field for a folder of this computer. In the window of the program, a
 * button next to it opens the one of the system to pick a folder. A browser
 * never tells the page where a folder is, so there is no button.
 */
export function FolderField({ value, onText, onPick = onText, ...rest }: Props) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const { busy, run } = useAction();
  const choose = desktop?.chooseFolder;
  const input = (
    <input
      className={names.input}
      spellCheck={false}
      {...rest}
      value={value}
      onChange={(event) => onText(event.target.value)}
    />
  );
  if (!choose) return input;
  const pick = () =>
    run('choose', async () => {
      const path = await choose(value);
      if (path) onPick(path);
    });
  return (
    <span className="folder-field">
      {input}
      <Button icon={FolderOpen} busy={busy !== null} onClick={() => void pick()}>
        {t('folder.choose')}
      </Button>
    </span>
  );
}
