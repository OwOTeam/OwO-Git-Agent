import { Tag as TagIcon } from 'lucide-react';
import { useState } from 'react';
import { SignatureLine, SignatureMark } from '../../features/SignatureMark';
import { TagActions, TagForm, TagPlaceLabel } from '../../features/TagParts';
import { useI18n } from '../../i18n';
import { useMenu } from '../../logic/menu';
import { useTagMenu } from '../../logic/menus';
import { useTags } from '../../logic/tags';
import { Labels } from '../../parts/Labels';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { Empty, Loading, Problem } from '../kit';
import type { PartProps } from './BranchesPane';

export function Tags({ project, status, refresh, head }: PartProps) {
  const { t, ago, dateTime } = useI18n();
  const { showRight } = useFrame();
  const state = useTags(project, status, refresh);
  const { tags, all } = state;
  const menu = useMenu();
  const entries = useTagMenu(project, status, state);
  const [name, setName] = useState<string | null>(null);
  const chosen = all.find((tag) => tag.name === name) ?? all[0];
  return (
    <Columns
      left={
        <>
          {head}
          <TagForm state={state} />
          {tags.error && <Problem error={tags.error} onRetry={tags.reload} />}
          {tags.loading && <Loading />}
          <ul className="rows" aria-label={t('tag.title')} hidden={!all.length}>
            {all.map((tag) => (
              <li key={tag.name} onContextMenu={(event) => menu.open(event, tag.name, entries(tag))}>
                <button
                  type="button"
                  className="pickrow"
                  aria-current={tag === chosen || undefined}
                  onClick={() => {
                    setName(tag.name);
                    showRight();
                  }}
                >
                  <span className="two">
                    <span className="top-line">
                      <Labels labels={[{ kind: 'tag', name: tag.name, current: false }]} />
                      <SignatureMark checked={state.signatures.get(tag.id)} />
                    </span>
                    <span className="small muted">
                      {tag.subject} · {ago(tag.date)}
                    </span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </>
      }
      rightKey={chosen?.name}
      rightLabel={chosen?.name}
      right={
        chosen ? (
          <>
            <div className="line">
              <h2 data-copyable>{chosen.name}</h2>
              <TagPlaceLabel state={state} tag={chosen} />
            </div>
            <div className="card stack">
              <p data-copyable>{chosen.subject}</p>
              <p className="small muted">{dateTime(chosen.date)}</p>
              <p className="mono muted">{chosen.commit}</p>
              <SignatureLine checked={state.signatures.get(chosen.id)} />
            </div>
            <TagActions state={state} tag={chosen} />
          </>
        ) : (
          <Empty icon={TagIcon} title={t('tag.empty')}>
            <p className="muted">{t('tag.empty_hint')}</p>
          </Empty>
        )
      }
    />
  );
}
