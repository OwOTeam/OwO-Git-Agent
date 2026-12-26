import { Package as PackageIcon, RefreshCw } from 'lucide-react';
import { useState } from 'react';
import type { PackagesView } from '../../api/packages';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { addUp, nextStep } from '../../lib/packages';
import { usePackages } from '../../logic/packages';
import { useKit } from '../../parts/kit';
import { Group } from './Group';
import './packages.css';

/** Below this many, looking through them is quicker than typing. */
const FEW = 8;
const FIRST_GROUPS = 10;

/** Which packages of other people a project uses. Only looks, and only at its own files. */
export function Packages({ project }: { project: Project }) {
  const { t, number } = useI18n();
  const { Button, Loading, Note, Problem, names } = useKit();
  const { read, hits, filter, setFilter, wanted, busy, again } = usePackages(project);
  const [shown, setShown] = useState(FIRST_GROUPS);
  const { data, error } = read;
  if (!data) {
    return error ? <Problem error={error} onRetry={read.reload} /> : <Loading label={t('packages.reading')} />;
  }
  const { direct, brought } = addUp(data);
  const found = hits.reduce((sum, one) => sum + one.direct.length + one.brought.length, 0);
  const rest = hits.length - shown;
  return (
    <div className="packages">
      {error && !busy && <Problem error={error} onRetry={() => void again()} />}
      <Overview view={data} />
      {data.cut && <Note>{t('packages.cut')}</Note>}
      {data.left_out > 0 && (
        <Note>{t('packages.groups_left_out', { count: data.left_out, number: number(data.left_out) })}</Note>
      )}
      {direct + brought > FEW && (
        <div className="packages__find">
          <input
            className={names.input}
            type="search"
            value={filter}
            placeholder={t('packages.find')}
            aria-label={t('packages.find')}
            onChange={(event) => setFilter(event.target.value)}
          />
          <span className={names.muted} role="status">
            {wanted && t('packages.found', { count: found, number: number(found) })}
          </span>
        </div>
      )}
      {hits.slice(0, shown).map((one) => (
        <Group key={`${one.group.kind} ${one.group.files[0]}`} hits={one} name={project.name} searching={wanted !== ''} />
      ))}
      {rest > 0 && (
        <Button kind="quiet" onClick={() => setShown(nextStep(shown, hits.length, 50))}>
          {t('packages.more_groups', { count: rest, number: number(rest) })}
        </Button>
      )}
      {!wanted && <Others others={data.others} />}
      {data.groups.length > 0 && data.bare > 0 && (
        <p className={names.muted}>{t('packages.bare', { count: data.bare, number: number(data.bare) })}</p>
      )}
      <div className="packages__end">
        <span className={names.muted}>{t('packages.local')}</span>
        <Button icon={RefreshCw} kind="quiet" busy={busy} onClick={() => void again()}>
          {t('packages.again')}
        </Button>
      </div>
    </div>
  );
}

/** What it is and why it matters comes first. */
function Overview({ view }: { view: PackagesView }) {
  const { t, number } = useI18n();
  const { Card, Empty, names } = useKit();
  const { direct, brought, partly } = addUp(view);
  if (!view.groups.length && !view.others.length) {
    return (
      <Empty icon={PackageIcon} title={t(view.bare ? 'packages.none' : 'packages.no_lists')}>
        <p className={names.muted}>
          {view.bare
            ? t('packages.none_text', { count: view.bare, number: number(view.bare) })
            : t('packages.no_lists_text')}
        </p>
      </Empty>
    );
  }
  // Nothing found is only the same as nothing used if everything could be read.
  const none = partly ? 'unread' : 'zero';
  const sum = direct ? (brought ? 'sum' : 'alone') : brought ? 'all' : none;
  return (
    <Card>
      <p className="packages__sum">
        {t(`packages.${sum}`, { count: direct || brought, direct: number(direct), brought: number(brought) })}
      </p>
      <p>{t('packages.why_text')}</p>
      {partly && sum !== 'unread' && <p className={names.muted}>{t('packages.partly')}</p>}
    </Card>
  );
}

/** Never as if there were no packages in there. */
function Others({ others }: { others: PackagesView['others'] }) {
  const { t, number } = useI18n();
  const { Card, names } = useKit();
  if (!others.length) return null;
  return (
    <Card title={t('packages.others')}>
      <p className={names.muted}>{t('packages.others_text')}</p>
      <ul className="packages__others" aria-label={t('packages.others')}>
        {others.map(({ name, files, count }) => (
          <li key={name}>
            <strong>{name}</strong>
            <span className="packages__files" data-copyable>
              {files.join(', ')}
              {count > files.length && ` … (${number(count)})`}
            </span>
          </li>
        ))}
      </ul>
    </Card>
  );
}
