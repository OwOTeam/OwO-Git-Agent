import { FileText } from 'lucide-react';
import { useState } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { keyOf } from '../../lib/bonds';
import { byName, filesIn, findFiles } from '../../lib/tree';
import { talkName } from '../../logic/cardWords';
import { useShowChange } from '../../logic/changes';
import type { MapState } from '../../logic/talkMap';
import { useKit } from '../../parts/kit';
import { useFirst } from '../../parts/useFirst';
import { ClashTag } from './Bonds';
import { Thing, Things } from './Things';

interface Props {
  project: Project;
  map: MapState;
  /** Its path. The whole project has none. */
  folder: string;
}

/** Every file of a folder that connects conversations, and which ones. */
export function SharedFiles({ project, map, folder }: Props) {
  const { t, language } = useI18n();
  const { Button, Window, names } = useKit();
  const [query, setQuery] = useState('');
  const show = useShowChange(project);
  const close = () => map.list(null);
  const all = map.files.files.map((file) => ({ ...file, path: file.id }));
  const mine = folder ? filesIn(folder, all) : all;
  // First those that somebody has to look at.
  const sorted = [...mine].sort((one, other) => Number(other.clashing.length > 0) - Number(one.clashing.length > 0) || byName(one.path, other.path));
  const hits = new Set(findFiles(mine.map(({ path }) => path), query, mine.length));
  const { first, left, more } = useFirst(sorted.filter(({ path }) => hits.has(path)));
  const people = new Map(map.talks.actors.map((actor) => [keyOf(actor), talkName(actor, t)]));
  const list = new Intl.ListFormat(language);
  return (
    <Window title={folder || t('talks.shared_file')} wide onClose={close}>
      <div className={names.stack}>
        <input
          type="search"
          className={names.input}
          value={query}
          placeholder={t('talks.shared_find')}
          aria-label={t('talks.shared_find')}
          onChange={(event) => setQuery(event.target.value)}
        />
        {!first.length && <p className={names.muted}>{t('talks.shared_no_hits')}</p>}
        <Things>
          {first.map(({ path, talks, clashing }) => (
            <Thing
              key={path}
              icon={FileText}
              onOpen={() => {
                close();
                void show(path);
              }}
              note={clashing.length > 0 && <ClashTag />}
              below={<p className={`shared-files__talks ${names.muted}`}>{list.format(talks.map((key) => people.get(key) ?? '').filter(Boolean))}</p>}
            >
              {folder ? path.slice(folder.length + 1) : path}
            </Thing>
          ))}
        </Things>
        {left > 0 && <Button kind="quiet" onClick={more}>{t('files.more', { count: left })}</Button>}
      </div>
    </Window>
  );
}
