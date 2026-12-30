import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { HubRules } from './hub-rules';
import { Repo, type World } from './world';

export interface Reply {
  status?: number;
  headers?: Record<string, string>;
  /** Text is sent as it is, everything else as JSON. */
  body?: unknown;
}

export const FEEDBACK_REPOSITORY = 'https://github.com/OwOTeam/OwO-Git-Agent';
const FEEDBACK_CALL = 'POST /repos/OwOTeam/OwO-Git-Agent/issues';
interface FeedbackIssue {
  title: string;
  body: string;
  labels: string[];
}

const TIME = '2026-12-24T07:00:00Z';
const HOSTILE = '<img src=x onerror="document.title=1"><script>document.title=2</script>**Bold** text, `code` and [a link](https://example.com).';

/** A repository on GitHub that remembers what was done to it. */
export class Hub {
  readonly calls: string[] = [];
  created: string | null = null;
  private hidden = false;
  rerun = false;
  readonly comments: string[] = [];
  readonly tags = new Set<string>();
  readonly issues = [{ number: 7, title: 'The menu is hard to read in dark mode', state: 'OPEN', reason: null as string | null, body: HOSTILE }];
  readonly feedback: FeedbackIssue[] = [];
  feedbackReply: Reply | undefined;
  readonly releases = [release(1, 'v0.9.0', false, '## First\n\n- Everything is new')];
  pull = { number: 12, title: 'Bring in the new menu', state: 'OPEN', merge: 'CLEAN' };
  uploaded = '';
  /** More runs, each with how it ended. `null` is still running, and `waiting` is not allowed to run yet. */
  ended: (string | null)[] = [];
  /** The first page. Without it, the view begins with the runs. */
  readme: string | null = null;
  readmePath = 'README.md';
  /** Sibling files with their text, or the reply when reading a listed file fails. */
  readonly readmeFiles = new Map<string, string | Reply>();
  readmeFolderAvailable = true;
  /** What is different about the repository. */
  details: Record<string, unknown> = {};
  readonly rules = new HubRules();
  /** For this program. A token without the right hears that there is nothing. */
  starred = false;
  mayStar = true;
  /** Stars from others. Without a number, GitHub does not say. */
  stars: number | null = 127;

  answer(call: string, body: string, url: string): Reply | undefined {
    this.calls.push(`${call} ${body.length < 2000 ? body : ''}`);
    const [method, address = ''] = call.split(' ');
    if (address === '/storage/log') {
      return {
        body: `${TIME.replace('Z', '.0000000Z')} ##[group]Run npm test\n${'a line of the log\n'.repeat(60)}\u001b[31mexpected 1, received 2\u001b[0m\n##[error]Process completed with exit code 1.\n`,
      };
    }
    if (address === '/user/starred/OwOTeam/OwO-Git-Agent') {
      if (method !== 'GET' && this.mayStar) this.starred = method === 'PUT';
      return { status: method === 'GET' ? (this.starred ? 204 : 404) : this.mayStar ? 204 : 404 };
    }
    if (call === 'GET /repos/OwOTeam/OwO-Git-Agent' && this.stars !== null) {
      return { body: { private: false, stargazers_count: this.stars + (this.starred ? 1 : 0) } };
    }
    if (call === FEEDBACK_CALL) {
      const number = this.feedback.push(JSON.parse(body) as FeedbackIssue);
      return this.feedbackReply ?? { status: 201, body: { number, html_url: `${FEEDBACK_REPOSITORY}/issues/${number}` } };
    }
    if (address.startsWith('/user/orgs')) return { body: [{ login: 'club' }] };
    if (call === 'POST /user/repos') {
      const wish = JSON.parse(body);
      this.created = wish.name;
      this.hidden = wish.private;
      return { status: 201, body: this.repository() };
    }
    if (address === '/graphql') return this.graphql(body);
    const path = address.replace(/^\/repos\/ann\/[\w-]+/, '');
    if (path === address) return undefined;
    if (method === 'GET' && path === '') return { body: this.repository() };
    const readme = method === 'GET' ? this.readmeReply(path) : undefined;
    if (readme) return readme;
    if (path === '/contents/docs/plan.svg') {
      return { body: '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60"><rect width="120" height="60" fill="teal"/></svg>' };
    }
    return this.rules.answer(method!, path, body) ?? this.actions(method!, path, url) ?? this.publishing(method!, path, body, url) ?? this.changes(method!, path, body);
  }

  private readmeReply(path: string): Reply | undefined {
    if (this.readme === null) return undefined;
    if (path === '/readme') {
      return { body: { path: this.readmePath, encoding: 'base64', content: Buffer.from(this.readme).toString('base64') } };
    }
    if (!path.startsWith('/contents')) return undefined;
    const folderOf = (file: string) => file.slice(0, Math.max(0, file.lastIndexOf('/')));
    const folder = folderOf(this.readmePath);
    const address = decodeURIComponent(path);
    if (address === (folder ? `/contents/${folder}` : '/contents')) {
      if (!this.readmeFolderAvailable) return { status: 403, body: { message: 'Cannot list contents' } };
      const files = [this.readmePath, ...this.readmeFiles.keys()].filter((file) => folderOf(file) === folder);
      return { body: files.map((path) => ({ type: 'file', path, name: path.slice(path.lastIndexOf('/') + 1) })) };
    }
    if (address.startsWith('/contents/')) {
      const file = this.readmeFiles.get(address.slice('/contents/'.length));
      return typeof file === 'string' ? { body: file } : file;
    }
    return undefined;
  }

  private repository() {
    const name = this.created ?? 'shop';
    return {
      owner: { login: 'ann' }, name, html_url: `https://github.com/ann/${name}`, description: 'A shop', private: this.hidden, stargazers_count: 12_345, forks_count: 1,
      default_branch: 'main', permissions: { push: true }, has_issues: true, has_wiki: true,
      clone_url: `https://github.com/ann/${name}.git`, ssh_url: `git@github.com:ann/${name}.git`,
      ...this.details,
    };
  }

  private actions(method: string, path: string, url: string): Reply | undefined {
    if (path.startsWith('/actions/runs?')) {
      const more = this.ended.map((end, at) => run(98 - at, end === 'waiting' ? end : end ? 'completed' : 'in_progress', end === 'waiting' ? null : end, `ended: ${end}`));
      const runs = [this.run(100), run(99, 'completed', 'success', 'docs: explain the menu'), ...more];
      return { body: { total_count: runs.length, workflow_runs: runs } };
    }
    if (path === '/actions/runs/100') return { body: this.run(100) };
    // The others only say how they ended, without any jobs.
    const other = this.ended[98 - Number(path.match(/^\/actions\/runs\/(\d+)$/)?.[1])];
    if (other === null) return { body: run(98 - this.ended.indexOf(null), 'in_progress', null, 'ended: null') };
    if (/^\/actions\/runs\/\d\d\/jobs/.test(path)) return { body: { jobs: [] } };
    if (path.startsWith('/actions/runs/100/jobs')) {
      const step = (number: number, name: string, conclusion: string) => ({ number, name, status: 'completed', conclusion });
      const job = (id: number, name: string, conclusion: string, steps: unknown[]) => ({
        id, name, status: 'completed', conclusion, started_at: TIME, completed_at: '2026-12-24T07:01:12Z', steps, html_url: 'https://github.com/x',
      });
      const failed = this.rerun ? 'success' : 'failure';
      return {
        body: { jobs: [
          job(1, 'All checks (Linux)', failed, [step(1, 'Set up job', 'success'), step(2, 'Run npm test', failed)]),
          job(2, 'Tests and installation (windows-2025)', 'success', [step(1, 'Set up job', 'success')]),
        ] },
      };
    }
    if (path === '/actions/jobs/1/logs') return { status: 302, headers: { location: `${url}/storage/log` } };
    if (path === '/actions/runs/100/rerun-failed-jobs') return (this.rerun = true), { status: 201, body: {} };
    if (path.startsWith('/actions/workflows?')) {
      const flow = (id: number, name: string, file: string) => ({ id, name, path: `.github/workflows/${file}`, state: 'active' });
      return { body: { workflows: [flow(1, 'CI', 'ci.yml'), flow(2, 'Nightly', 'nightly.yml')] } };
    }
    if (path === '/actions/workflows/2/dispatches' && method === 'POST') return { body: { workflow_run_id: 100 } };
    return undefined;
  }

  private run(id: number) {
    return run(id, 'completed', this.rerun ? 'success' : 'failure', 'feat: a new menu with a rather long subject that has to be cut');
  }

  private publishing(method: string, path: string, body: string, url: string): Reply | undefined {
    if (path.startsWith('/git/ref/tags/')) return this.tags.has(path.slice(14)) ? { body: {} } : { status: 404, body: {} };
    if (path === '/releases/generate-notes') return { body: { name: 'v1.0.0', body: '## What changed\n\n- A new menu' } };
    if (path.startsWith('/releases?')) return { body: this.releases };
    if (method === 'POST' && path === '/releases') {
      const { tag_name, body: notes, draft } = JSON.parse(body);
      const made = release(2, tag_name, draft, notes);
      this.releases.unshift(made);
      return { status: 201, body: made };
    }
    const found = this.releases.find((item) => path === `/releases/${item.id}`);
    if (found && method === 'PATCH') {
      const { name, body: notes, draft } = JSON.parse(body);
      return { body: Object.assign(found, { name, body: notes, draft }) };
    }
    if (found && method === 'GET') return { body: { ...found, upload_url: `${url}/repos/ann/shop/upload/${found.id}{?name}` } };
    if (path.startsWith('/upload/')) {
      const asset = { name: 'shop.zip', size: body.length, download_count: 0, browser_download_url: 'https://github.com/x' };
      this.uploaded = body;
      this.releases[0]!.assets.push(asset);
      return { status: 201, body: asset };
    }
    return undefined;
  }

  private changes(method: string, path: string, body: string): Reply | undefined {
    if (method === 'POST' && path === '/issues') {
      const { title, body: text } = JSON.parse(body);
      this.issues.unshift({ number: 8, title, state: 'OPEN', reason: null, body: text });
      return { status: 201, body: { number: 8 } };
    }
    if (/^\/issues\/\d+\/comments$/.test(path)) return this.comments.push(JSON.parse(body).body), { status: 201, body: {} };
    const issue = this.issues.find((item) => path === `/issues/${item.number}`);
    if (issue && method === 'PATCH') {
      const { state, state_reason } = JSON.parse(body);
      Object.assign(issue, { state: state.toUpperCase(), reason: state_reason.toUpperCase() });
      return { body: {} };
    }
    if (method === 'PATCH' && path.startsWith('/pulls/')) return { body: {} };
    if (method === 'POST' && path === '/pulls') {
      this.pull = { number: 13, title: JSON.parse(body).title, state: 'OPEN', merge: 'CLEAN' };
      return { status: 201, body: { number: 13 } };
    }
    if (method === 'PUT' && /^\/pulls\/\d+\/merge$/.test(path)) {
      if (JSON.parse(body).sha !== 'c0ffee') return { status: 409, body: { message: 'Head branch was modified' } };
      this.pull.state = 'MERGED';
      return { body: { merged: true } };
    }
    if (method === 'DELETE' && path.startsWith('/git/refs/heads/')) return { status: 204 };
    return undefined;
  }

  private graphql(body: string): Reply {
    const repository = (part: object) => ({ body: { data: { repository: part } } });
    const { query, variables } = JSON.parse(body);
    if (/refUpdateRule|branchProtectionRules/.test(query)) return this.rules.graphql(variables);
    if (query.includes('rulesets(')) return this.rules.own.graphql();
    if (query.startsWith('mutation')) return { body: { data: { markPullRequestReadyForReview: { pullRequest: { number: 13 } } } } };
    const talk = { nodes: this.comments.map((text) => ({ author: { login: 'ann' }, body: text, createdAt: TIME, url: 'https://github.com/x' })) };
    const page = <T,>(nodes: T[]) => ({ totalCount: nodes.length, pageInfo: { hasNextPage: false, endCursor: null }, nodes });
    const issue = (item: Hub['issues'][number]) => ({
      ...item, stateReason: item.reason, url: 'https://github.com/x', createdAt: TIME, updatedAt: TIME, author: { login: 'bob' },
      comments: { totalCount: this.comments.length }, labels: { nodes: [{ name: 'bug' }, { name: 'accessibility' }] }, talk,
    });
    const open = query.includes('[OPEN]');
    if (query.startsWith('query Issues')) return repository({ issues: page(this.issues.filter((item) => (item.state === 'OPEN') === open).map(issue)) });
    if (query.startsWith('query Issue(')) {
      const found = this.issues.find((item) => item.number === variables.number);
      return repository({ issue: found ? issue(found) : null });
    }
    const pull = {
      id: 'PR_1', ...this.pull, isDraft: false, url: 'https://github.com/x', createdAt: TIME, author: { login: 'bob' }, headRefName: 'topic',
      baseRefName: 'main', headRefOid: 'c0ffee', isCrossRepository: false, reviewDecision: this.rules.review, latestOpinionatedReviews: { nodes: this.rules.opinions.map((state) => ({ state })) }, comments: { totalCount: this.comments.length },
      body: HOSTILE, mergeStateStatus: this.pull.merge, changedFiles: 3, additions: 40, deletions: 8, talk,
      reviews: { nodes: [{ author: { login: 'eva' }, body: 'Looks good.', state: 'APPROVED', submittedAt: TIME, url: 'https://github.com/x' }] },
      commits: { nodes: [{ commit: { statusCheckRollup: { state: 'SUCCESS', contexts: { nodes: [
        { __typename: 'CheckRun', name: 'All checks (Linux)', status: 'COMPLETED', conclusion: 'SUCCESS', detailsUrl: 'https://github.com/x', checkSuite: { workflowRun: { databaseId: 100, workflow: { name: 'CI' } } } },
        { __typename: 'StatusContext', context: 'preview', state: 'SUCCESS', targetUrl: null },
      ] } } } }] },
    };
    if (query.startsWith('query Pulls')) return repository({ pullRequests: page((this.pull.state === 'OPEN') === open ? [pull] : []) });
    return repository({ pullRequest: pull });
  }
}

function run(id: number, status: string, conclusion: string | null, title: string) {
  return {
    id, name: 'CI', display_title: title, head_branch: 'main', event: 'push', status, conclusion, run_number: id - 90, run_attempt: 1,
    head_sha: 'c0ffee00c0ffee', triggering_actor: { login: 'ann' }, run_started_at: TIME, updated_at: TIME, html_url: 'https://github.com/x',
  };
}

function release(id: number, tag: string, draft: boolean, notes: string) {
  return {
    id, tag_name: tag, name: tag, body: notes, draft, prerelease: false, author: { login: 'ann' }, created_at: TIME,
    published_at: draft ? null : TIME, html_url: 'https://github.com/x', assets: [] as object[],
  };
}

/**
 * Repositories in a folder take the place of those on github.com. Git thinks it
 * talks through SSH; a script answers with the repository from the folder.
 */
export function hosted(world: World, name: string) {
  const folder = join(world.folder, 'hosted');
  const bare = Repo.create(join(folder, `ann/${name}.git`));
  bare.git('config', 'core.bare', 'true');
  const ssh = join(world.folder, 'ssh');
  writeFileSync(ssh, `#!/bin/sh\nfor last; do :; done\ncd '${folder}' && eval "$last"\n`, { mode: 0o755 });
  const config = `[user]\n\tname = Ann\n\temail = ann@example.com\n[core]\n\tsshCommand = ${ssh}\n`;
  writeFileSync(join(world.folder, 'gitconfig'), config);
  return bare;
}

export function signedIn(world: World) {
  mkdirSync(world.folder, { recursive: true });
  writeFileSync(join(world.folder, 'signed-in'), '');
}
