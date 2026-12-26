import { Tag as TagIcon } from 'lucide-react';
import { useState } from 'react';
import { SignatureLine, SignatureMark } from '../../features/SignatureMark';
import { TagActions, TagForm } from '../../features/TagParts';
import { TagDifference, TagStateLabel, TagSummary } from '../../features/TagSync';
import { useI18n } from '../../i18n';
import { useMenu } from '../../logic/menu';
import { useTagMenu } from '../../logic/menus';
import { useTags } from '../../logic/tags';
import { Gliding } from '../../parts/Gliding';
import { Labels } from '../../parts/Labels';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { Empty, Loading, Problem } from '../kit';
import type { PartProps } from './BranchesPane';

export function Tags({ project, status, refresh, head }: PartProps) {
  const { t, ago, dateTime } = useI18n();
  const { showRight } = useFrame();
  const state = useTags(project, status, refresh);
  const { tags, shown } = state;
  const menu = useMenu();
  const entries = useTagMenu(project, status, state);
  const [name, setName] = useState<string | null>(null);
  const chosen = shown.find((row) => row.name === name) ?? shown[0];
  return (
    <Columns
      left={
        <>
          {head}
          <TagForm state={state} />
          {tags.error && <Problem error={tags.error} onRetry={tags.reload} />}
          {tags.loading && <Loading />}
          <TagSummary state={state} />
          <Gliding className="rows" aria-label={t('tag.title')} hidden={!shown.length}>
            {shown.map((row) => (
              <li key={row.name} onContextMenu={(event) => menu.open(event, row.name, entries(row))}>
                <button
                  type="button"
                  className="pickrow"
                  aria-current={row === chosen || undefined}
                  onClick={() => {
                    setName(row.name);
                    showRight();
                  }}
                >
                  <span className="two">
                    <span className="top-line ends">
                      <span className="top-line">
                        <Labels labels={[{ kind: 'tag', name: row.name, current: false }]} />
                        {row.here && <SignatureMark checked={state.signatures.get(row.here.id)} />}
                      </span>
                      <TagStateLabel state={row.state} />
                    </span>
                    <span className="small muted">
                      {row.here ? `${row.here.subject} · ${ago(row.here.date)}` : (row.there?.subject ?? t('tag.not_here'))}
                    </span>
                  </span>
                </button>
              </li>
            ))}
          </Gliding>
        </>
      }
      rightKey={chosen?.name}
      rightLabel={chosen?.name}
      right={
        chosen ? (
          <>
            <div className="line">
              <h2 data-copyable>{chosen.name}</h2>
              <TagStateLabel state={chosen.state} />
            </div>
            <TagDifference state={state} row={chosen} />
            <div className="card stack">
              {chosen.here ? (
                <>
                  <p data-copyable>{chosen.here.subject}</p>
                  <p className="small muted">{dateTime(chosen.here.date)}</p>
                  <p className="mono prose muted">{chosen.here.commit}</p>
                  <SignatureLine checked={state.signatures.get(chosen.here.id)} />
                </>
              ) : (
                <>
                  <p>{chosen.there?.subject ?? t('tag.not_here')}</p>
                  <p className="mono prose muted">{chosen.there?.commit}</p>
                </>
              )}
            </div>
            <TagActions state={state} row={chosen} />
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
