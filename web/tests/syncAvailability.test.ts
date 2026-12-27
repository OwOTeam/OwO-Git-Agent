import { describe, expect, it } from 'vitest';
import { translate, type Translate } from '../src/i18n';
import { syncAvailability } from '../src/logic/syncAvailability';

const t: Translate = (key, values) => translate('en', key, values);
const ready = { has_remotes: true, branch: 'main', head: 'abc', upstream: 'origin/main', upstream_gone: false };

describe('sync availability', () => {
  it('uses the missing remote reason even on an empty branch', () => {
    const reason = t('sync.no_remote');
    expect(syncAvailability(t, { ...ready, has_remotes: false, head: null, upstream: null }))
      .toEqual({ fetch: reason, pull: reason, push: reason });
  });

  it('allows a first push and distinguishes a deleted upstream', () => {
    expect(syncAvailability(t, { ...ready, upstream: null }))
      .toEqual({ fetch: undefined, pull: t('sync.no_upstream'), push: undefined });
    expect(syncAvailability(t, { ...ready, upstream_gone: true }))
      .toEqual({ fetch: undefined, pull: t('sync.upstream_gone', { branch: 'origin/main' }), push: undefined });
    expect(syncAvailability(t, ready)).toEqual({ fetch: undefined, pull: undefined, push: undefined });
  });

  it('requires a branch and a commit to push a branch, and only a remote to push a tag', () => {
    const detached = { ...ready, branch: null, upstream: null };
    expect(syncAvailability(t, detached))
      .toEqual({ fetch: undefined, pull: t('sync.detached'), push: t('sync.detached') });
    expect(syncAvailability(t, { ...ready, head: null, upstream: null }).push).toBe(t('sync.no_commit'));
    expect(syncAvailability(t, detached, 'tags').push).toBeUndefined();
  });
});
