import type { On } from './api-parts';
import { rule, type HubRules } from './hub-rules';
import { expect } from './world';

/** What GitHub demands of a branch, from both kinds of protection. */
export async function useBranchRules(on: On, rules: HubRules) {
  rules.active = [
    rule('non_fast_forward'),
    rule('pull_request', { required_approving_review_count: 1, allowed_merge_methods: ['squash'], required_review_thread_resolution: true }),
    rule('required_status_checks', { required_status_checks: [{ context: 'build' }], strict_required_status_checks_policy: true }, 9),
    rule('commit_message_pattern', { operator: 'starts_with', pattern: 'feat', negate: false }),
    rule('max_file_size', { max_file_size: 5 }),
    rule('future_rule', { minutes: 5 }),
  ];
  rules.resting = [{ id: 8, name: 'Later', enforcement: 'disabled' }];
  rules.older.refUpdateRule = { pattern: 'main', allowsForcePushes: false, allowsDeletions: false, viewerCanPush: true };
  rules.protected = ['main'];
  const { data } = await on('get', '/github/branch-rules', { branch: 'main' });
  expect(data.sets.map((set: { name: string }) => set.name)).toEqual(['Keep main safe', 'Rules of the club']);
  expect(data.sets[0].rules.at(-1)).toEqual({ kind: 'unknown', name: 'future_rule', exception: 'never' });
  expect(data).toMatchObject({ older: { sight: 'part' }, resting: [{ name: 'Later', rest: 'off' }] });
  const held = (await on('get', '/github/pulls/{number}/rules', { number: '12' })).data;
  expect(held).toMatchObject({ branch: 'main', told: 'part' });
  expect(held.obstacles[0]).toMatchObject({ verdict: 'blocked', set: 'Rules of the club', rule: { kind: 'checks', names: ['build'] } });
  expect(held.obstacles).toHaveLength(5);
  await on('get', '/integrate/rules', { source: 'main' });
  expect((await on('get', '/github/protected-branches')).data).toEqual({ remote: 'origin', branches: ['main'], more: false });
  await changeRules(on, rules);
}

/** Every way to change a ruleset, and one that comes too late. */
async function changeRules(on: On, rules: HubRules) {
  const branch = 'main';
  const act = async (plan: object) => {
    const { seen } = (await on('post', '/github/branch-rules/preview', {}, { branch, plan })).data;
    return (await on('post', '/github/branch-rules/change', {}, { branch, plan, seen })).data;
  };
  const { wish } = (await on('get', '/github/branch-rules/form', { branch })).data;
  const strict = { ...wish, pull_request: true, approvals: 3, signatures: true, checks: ['never seen'] };
  const { data } = await on('post', '/github/branch-rules/preview', {}, { branch, plan: { does: 'create', name: 'New', wish: strict, admins: false } });
  expect(data.warnings.map((warning: { kind: string }) => warning.kind)).toEqual(['alone', 'never_ran']);
  const { set } = await act({ does: 'create', name: 'New', wish, admins: true });
  await on('get', '/github/branch-rules/form', { branch, set: String(set) });
  const late = await on('post', '/github/branch-rules/change', {}, { branch, plan: { does: 'delete', set }, seen: 'old' });
  expect(late.data).toMatchObject({ code: '30900_branch_rules_changed' });
  await act({ does: 'change', set, name: 'New', wish: { ...wish, approvals: 1, pull_request: true }, admins: false });
  await act({ does: 'switch', set, on: false });
  const { kept } = await act({ does: 'delete', set });
  expect((await on('get', '/github/branch-rules', { branch })).data.removed).toMatchObject([{ key: kept, name: 'New' }]);
  await act({ does: 'restore', kept });
  expect(rules.own.sent.map(({ method }) => method)).toEqual(['POST', 'PUT', 'PUT', 'DELETE', 'POST']);
}
