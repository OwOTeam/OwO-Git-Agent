import { Boxes, Check, CloudDownload, Download, Link2, Plus, RefreshCw, Trash2 } from 'lucide-react';
import type { Submodule } from '../../api/submodules';
import type { Project } from '../../api/types';
import { useI18n, type Translate } from '../../i18n';
import { canAdvance, canOpen, canRedirect, canRemove, hasWork, hurdleOf, isBehind } from '../../lib/submodules';
import { useRemoveSubmodule } from '../../logic/submoduleEdits';
import { shortened, useSubmodules } from '../../logic/submodules';
import { useTools } from '../../logic/tools';
import { useKit, type Tone } from '../../parts/kit';
import { Labels } from '../../parts/Labels';
import { Origin, reasonOf } from './parts';
import { OpenButton } from './StepView';
import './submodules.css';

/** All submodules: where they are, where they should be, and the way there. */
export function Submodules({ project }: { project: Project }) {
  const { t } = useI18n();
  const { Button, Empty, Loading, Problem, names } = useKit();
  const tools = useTools();
  const { data, error, reload } = useSubmodules(project);
  if (!data) return error ? <Problem error={error} onRetry={reload} /> : <Loading />;
  const add = (
    <Button icon={Plus} onClick={() => tools.open({ kind: 'new_submodule', project, back: true })}>
      {t('submodules.add')}
    </Button>
  );
  // The file can be there without any that Git knows.
  if (!data.length) {
    return (
      <Empty icon={Boxes} title={t('submodules.none')}>
        {add}
      </Empty>
    );
  }
  const behind = data.filter((one) => isBehind(one) && !hurdleOf(one)).length;
  const update = (paths: string[] | null) => tools.open({ kind: 'update_submodules', project, paths, back: true });
  return (
    <>
      <div className="submodules-head">
        <p className={names.muted}>{t('submodules.text')}</p>
        {add}
        {behind > 0 && (
          <Button icon={Download} kind="primary" onClick={() => update(null)}>
            {t('submodules.update_all', { count: behind })}
          </Button>
        )}
      </div>
      {data.map((one) => (
        <SubmoduleCard key={one.path} project={project} one={one} onUpdate={() => update([one.path])} />
      ))}
    </>
  );
}

const TONES: Record<Submodule['standing']['is'], Tone> = {
  same: 'good',
  newer: 'plain',
  missing: 'warning',
  older: 'warning',
  apart: 'warning',
  unknown: 'warning',
  conflict: 'problem',
};

function standingText({ standing }: Submodule, t: Translate) {
  if (standing.is === 'older' || standing.is === 'newer') return t(`submodules.is_${standing.is}`, { count: standing.by });
  return t(`submodules.is_${standing.is}`);
}

function SubmoduleCard({ project, one, onUpdate }: { project: Project; one: Submodule; onUpdate: () => void }) {
  const { t } = useI18n();
  const tools = useTools();
  const { busy, remove } = useRemoveSubmodule(project);
  const { Button, Card, Note, Tag, names } = useKit();
  const { standing } = one;
  const reason = reasonOf(one, t);
  const missing = standing.is === 'missing';
  const work = !reason && hasWork(one);
  const action = missing ? 'download' : standing.is === 'same' ? 'use_address' : standing.is === 'newer' ? 'go_back' : 'update';
  return (
    <Card title={one.path}>
      <div className="submodule-marks">
        <Tag tone={TONES[standing.is]} icon={standing.is === 'same' ? Check : undefined}>
          {standingText(one, t)}
        </Tag>
        {one.branch && <Labels labels={[{ kind: 'branch', name: one.branch, current: false }]} />}
        {one.operation && <Tag tone="warning">{t(`operation.${one.operation}`)}</Tag>}
      </div>
      <Origin one={one} />
      <p className={names.muted} data-copyable>
        {one.noted && t('submodules.noted', { commit: shortened(one.noted) })}
        {one.noted && one.open && ' · '}
        {one.open && t('submodules.open', { commit: shortened(one.open) })}
      </p>
      {standing.is === 'apart' && (
        <p className={names.muted}>{t('submodules.apart', { missing: standing.missing, extra: standing.extra })}</p>
      )}
      {one.untracked > 0 && <p className={names.muted}>{t('submodules.untracked', { count: one.untracked })}</p>}
      {one.inner > 0 && <p className={names.muted}>{t('submodules.inner', { count: one.inner })}</p>}
      {reason && (
        <Note>
          <p>{reason}</p>
        </Note>
      )}
      {(work || canOpen(one) || canAdvance(one) || canRedirect(one) || canRemove(one)) && (
      <div className={names.row}>
        {canOpen(one) && <OpenButton project={project} path={one.path} />}
        {work && (
          <Button icon={missing ? Download : RefreshCw} label={t(`submodules.${action}_name`, { path: one.path })} onClick={onUpdate}>
            {t(`submodules.${action}`)}
          </Button>
        )}
        {canAdvance(one) && (
          <Button
            icon={CloudDownload}
            label={t('submodules.newest_name', { path: one.path })}
            onClick={() => tools.open({ kind: 'newest_submodule', project, one })}
          >
            {t('submodules.newest')}
          </Button>
        )}
        {canRedirect(one) && (
          <Button
            icon={Link2}
            label={t('submodules.address_name', { path: one.path })}
            onClick={() => tools.open({ kind: 'submodule_address', project, one })}
          >
            {t('submodules.address_change')}
          </Button>
        )}
        {canRemove(one) && (
          <Button
            kind="remove"
            icon={Trash2}
            busy={busy !== null}
            label={t('submodules.remove_name', { path: one.path })}
            onClick={() => void remove(one.path)}
          >
            {t('submodules.remove')}
          </Button>
        )}
      </div>
      )}
    </Card>
  );
}
