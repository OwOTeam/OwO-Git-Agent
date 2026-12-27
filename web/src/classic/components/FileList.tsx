import type { ChangeKind } from '../../api/types';
import { FlatPaths } from '../../features/files/FlatPaths';
import { useI18n } from '../../i18n';
import { LETTERS } from '../../parts/letters';
import type { FlatFilesProps, PathFile } from '../../parts/kit';
import { Button } from './ui';

/** What happened to a file. */
export function Kind({ of }: { of: ChangeKind }) {
  const { t } = useI18n();
  return (
    <abbr className={`kind kind--${of}`} title={t(`change.${of}`)}>
      {LETTERS[of]}
    </abbr>
  );
}

const look = { list: 'files', current: 'files__current', name: 'files__name', folder: 'files__folder', Kind, Button };

export function FileList<File extends PathFile>(props: FlatFilesProps<File>) {
  return <FlatPaths {...props} look={look} />;
}
