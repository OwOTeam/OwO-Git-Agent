import { Download, ListPlus, Package, Paperclip, Pencil, Plus, Send, Trash2 } from 'lucide-react';
import { WritingField } from '../WritingField';
import type { Release } from '../../api/types';
import { useI18n } from '../../i18n';
import type { HubProps } from '../../logic/hosting';
import { useReleases, type ReleasesState } from '../../logic/releases';
import { useKit } from '../../parts/kit';
import { GitHubLink, OutLink } from '../../parts/OutLink';
import { Tick } from '../../parts/Tick';
import { Prose } from '../preview/Prose';
import type { SectionProps } from './GitHubView';
import { PagedList } from './parts';

export function Releases({ head, ...hub }: SectionProps) {
  const { t, ago } = useI18n();
  const { Button, Empty, Panes, Row, Tag, names, useShowRight } = useKit();
  const showRight = useShowRight();
  const state = useReleases(hub);
  const { list, release, draft } = state;
  return (
    <Panes
      head={head}
      rightKey={draft ? `+${draft.id}` : String(release?.id)}
      rightLabel={draft ? t('release.new') : release?.title}
      left={
        <>
          {hub.repository.can_write && (
            <div className={names.stack}>
              <div className={names.row}>
                <Button
                  icon={Plus}
                  disabled={!state.free.length}
                  disabledReason={state.tagPushReason}
                  onClick={() => {
                    state.startNew();
                    showRight();
                  }}
                >
                  {t('release.new')}
                </Button>
              </div>
              {!state.free.length && <p className={names.muted}>{t('release.needs_tag')}</p>}
            </div>
          )}
          <PagedList list={list} label={t('hub.releases')} empty={<p className={names.muted}>{t('release.empty')}</p>}>
            {list.all.map((item) => (
              <Row
                key={item.id}
                current={!draft && item === release}
                title={item.title}
                marks={
                  <>
                    {item.draft && <Tag>{t('release.draft')}</Tag>}
                    {item.prerelease && <Tag>{t('release.prerelease')}</Tag>}
                  </>
                }
                note={`${item.tag} · ${ago(item.published_at ?? item.created_at)}`}
                onOpen={() => {
                  void state.choose(item.id);
                  showRight();
                }}
              />
            ))}
          </PagedList>
        </>
      }
      right={
        draft ? (
          <ReleaseForm state={state} />
        ) : release ? (
          <ReleaseView hub={hub} state={state} release={release} />
        ) : (
          <Empty icon={Package} title={t('release.empty')}>
            <p className={names.muted}>{t('release.empty_text')}</p>
          </Empty>
        )
      }
    />
  );
}

function ReleaseForm({ state }: { state: ReleasesState }) {
  const { t } = useI18n();
  const { Button, Field, names } = useKit();
  const draft = state.draft!;
  const { change, busy } = state;
  return (
    <form
      className={names.stack}
      onSubmit={(event) => {
        event.preventDefault();
        void state.save();
      }}
    >
      <h2>{t(draft.id === null ? 'release.new' : 'release.change')}</h2>
      {draft.id === null ? (
        <Field label={t('release.tag')}>
          <select className={names.input} value={draft.tag} onChange={(event) => change({ tag: event.target.value })}>
            {state.free.map((tag) => (
              <option key={tag.name}>{tag.name}</option>
            ))}
          </select>
        </Field>
      ) : (
        <p className={names.muted}>{draft.tag}</p>
      )}
      <Field label={t('hub.title')}>
        <input className={names.input} value={draft.title} placeholder={draft.tag} onChange={(event) => change({ title: event.target.value })} />
      </Field>
      <Field label={t('release.notes')} hint={t('hub.markdown')}>
        <WritingField className={names.input} rows={12} value={draft.notes} onChange={(event) => change({ notes: event.target.value })} />
      </Field>
      <div className={names.row}>
        <Button icon={ListPlus} busy={busy === 'notes'} disabledReason={state.tagPushReason} onClick={() => void state.suggest()}>
          {t('release.suggest')}
        </Button>
      </div>
      <label className={names.check}>
        <input type="checkbox" checked={draft.prerelease} onChange={(event) => change({ prerelease: event.target.checked })} />
        {t('release.is_prerelease')}
      </label>
      <div className={names.row}>
        <Button type="submit" kind="primary" busy={busy === 'save'}
          disabledReason={draft.id === null ? state.tagPushReason : undefined}>
          {t('release.save_draft')}
        </Button>
        <Button icon={Send} busy={busy === 'publish'} disabledReason={draft.id === null ? state.tagPushReason : undefined}
          onClick={() => void state.publish()}>
          {t('release.publish')}
        </Button>
        <Button kind="quiet" onClick={state.stop}>
          {t('common.cancel')}
        </Button>
      </div>
    </form>
  );
}

function ReleaseView({ hub, state, release }: { hub: HubProps; state: ReleasesState; release: Release }) {
  const { t, dateTime, size } = useI18n();
  const { Button, Card, Tag, names } = useKit();
  const { busy } = state;
  return (
    <>
      <div className={names.stack}>
        <div className="hub-line">
          <h2 data-copyable>{release.title}</h2>
          {release.draft && <Tag>{t('release.draft')}</Tag>}
        </div>
        <p className={names.muted}>
          {release.tag} · {release.author} · {dateTime(release.published_at ?? release.created_at)}
        </p>
        <div className={names.row}>
          {hub.repository.can_write && (
            <>
              {release.draft && (
                <Button kind="primary" icon={Send} busy={busy === 'publish'} onClick={() => void state.publishDraft(release)}>
                  {t('release.publish')}
                </Button>
              )}
              <Button icon={Pencil} onClick={() => state.startChange(release)}>
                {t('release.edit')}
              </Button>
              {release.draft && (
                <Button kind="remove" icon={Trash2} busy={busy === 'delete'} onClick={() => void state.remove(release)}>
                  {t('release.delete')}
                </Button>
              )}
            </>
          )}
          <GitHubLink href={release.url} label={t('hub.open_page')} />
        </div>
      </div>
      <Card>
        {release.notes.trim() ? <Prose text={release.notes} /> : <p className={names.muted}>{t('release.no_notes')}</p>}
      </Card>
      <Card title={t('release.files')}>
        <div className={names.stack}>
          {release.assets.length === 0 && <p className={names.muted}>{t('release.no_files')}</p>}
          <ul className="steps">
            {release.assets.map((asset) => (
              <li key={asset.name}>
                <OutLink href={asset.url} icon={Download}>
                  {asset.name}
                </OutLink>
                <span className={names.muted}>
                  {size(asset.size)} · {t('release.downloads', { count: asset.downloads })}
                </span>
              </li>
            ))}
          </ul>
          {hub.repository.can_write && (
            <label className="attach">
              <Paperclip size={16} aria-hidden />
              {t(busy === 'attach' ? 'release.attaching' : 'release.attach')}
              <Tick
                type="file"
                multiple
                busy={busy !== null}
                onChange={(event) => {
                  const files = [...(event.target.files ?? [])];
                  event.target.value = '';
                  if (files.length) void state.attach(release, files);
                }}
              />
            </label>
          )}
        </div>
      </Card>
    </>
  );
}
