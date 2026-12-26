import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import type { Contributors, Summary } from '../src/api/types';
import { MARKS } from '../src/lib/boardMarks';
import { arrange, roundUp } from '../src/lib/contributions';
import { reflow, splitTrailers } from '../src/lib/message';
import { gitHubPage } from '../src/lib/remoteUrl';
import { moveItem } from '../src/lib/order';
import { projectStates } from '../src/lib/projectState';
import { windowTitle } from '../src/lib/version';
import { readLabels } from '../src/parts/Labels';

describe('projectStates', () => {
  const summary = { conflicts: 0, staged: 0, modified: 0, untracked: 0, ahead: 0, behind: 0, unpublished: false, leaks: { urgent: 0 } };
  const names = (part: object) => projectStates({ ...summary, ...part } as Summary).map((state) => state.name);

  it('names each kind and leaves out what is not there', () => {
    expect(names({})).toEqual([]);
    expect(names({ untracked: 2, staged: 1, ahead: 1 })).toEqual(['staged', 'untracked', 'ahead']);
    expect(names({ conflicts: 1, leaks: { urgent: 2 } })).toEqual(['leaks', 'conflicts']);
    expect(projectStates({ ...summary, unpublished: true } as Summary)).toEqual([{ name: 'unpublished', count: null }]);
  });

  it('says nothing about a project that cannot be read', () => {
    expect(names({ error: 'folder_missing', modified: 3 })).toEqual([]);
  });
});

describe('messages', () => {
  it('separates notes about the commit from its text', () => {
    const { text, trailers } = splitTrailers('Why it matters.\n\nCo-authored-by: Bob <bob@x>\nReviewed-by: Cid');
    expect(text).toBe('Why it matters.');
    expect(trailers.map((item) => item.name)).toEqual(['Co-authored-by', 'Reviewed-by']);
    expect(splitTrailers('Note: this stays').trailers).toEqual([]);
  });

  it('joins the lines of a sentence and leaves lists and code alone', () => {
    const long = 'POST sorts documents by how well they answer a query, in the';
    expect(reflow(`${long}\nshape others share.`)).toBe(`${long} shape others share.`);
    expect(reflow(`- ${long}\n  shape others share\n- second`)).toBe(`- ${long} shape others share\n- second`);
    expect(reflow('short\nlines')).toBe('short\nlines');
    expect(reflow(`${long}\n\nnext`)).toBe(`${long}\n\nnext`);
    const code = `\`\`\`\n${long}\nsecond line of code\n\`\`\``;
    expect(reflow(code)).toBe(code);
    expect(reflow(`${long}\n    indented code`)).toBe(`${long}\n    indented code`);
  });
});

describe('readLabels', () => {
  it('tells branches, remote branches and tags apart', () => {
    const labels = readLabels(['HEAD -> main', 'feat/x', 'origin/main', 'origin/HEAD', 'tag: v1'], new Set(['origin']));
    expect(labels).toEqual([
      { kind: 'branch', name: 'main', current: true },
      // A slash alone does not make it a remote branch.
      { kind: 'branch', name: 'feat/x', current: false },
      { kind: 'remote', name: 'origin/main', current: false },
      { kind: 'tag', name: 'v1', current: false },
    ]);
  });
});

describe('contributions', () => {
  const week = (start: string, commits: number) => ({ start, commits, added: commits * 10, removed: 1 });
  const now = Date.parse('2026-12-24T12:00:00Z');
  const data: Contributors = {
    people: [
      {
        name: 'Ann',
        emails: ['a@x'],
        commits: 5,
        added: 50,
        removed: 3,
        weeks: [week('2026-12-07', 2), week('2026-12-21', 3)],
      },
      { name: 'Bob', emails: ['b@x'], commits: 1, added: 10, removed: 1, weeks: [week('2024-01-01', 1)] },
    ],
    others: 0,
    commits: 6,
  };

  it('gives everybody the same weeks up to today', () => {
    const { all, shares } = arrange(data, 'month', now);
    expect(all).toHaveLength(5);
    expect([all.at(-1)!.from, all.at(-1)!.to]).toEqual(['2026-12-21', '2026-12-27']);
    expect(all.map((bar) => bar.commits)).toEqual([0, 0, 2, 0, 3]);
    // Bob did nothing in this time.
    expect(shares.map((share) => [share.person.name, share.commits])).toEqual([['Ann', 5]]);
  });

  it('puts several weeks into one bar when there are many', () => {
    const { all, shares } = arrange(data, 'all', now);
    expect(all.length).toBeLessThanOrEqual(53);
    expect(all[0]!.from).toBe('2024-01-01');
    expect(all.reduce((sum, bar) => sum + bar.commits, 0)).toBe(6);
    expect(shares).toHaveLength(2);
  });

  it('ends the scale at a round number', () => {
    expect([0, 1, 3, 5, 7, 11, 23, 203, 260, 1000].map(roundUp)).toEqual([1, 1, 4, 6, 8, 20, 30, 250, 300, 1000]);
    // Nobody makes half a commit, so the middle of the scale is a whole number.
    for (let value = 2; value < 3000; value++) {
      expect(roundUp(value)).toBeGreaterThanOrEqual(value);
      expect(roundUp(value) % 2).toBe(0);
    }
  });
});

it('moves an item and leaves the original list alone', () => {
  const list = ['a', 'b', 'c'];
  expect(moveItem(list, 0, 2)).toEqual(['b', 'c', 'a']);
  expect(moveItem(list, 0, 3)).toBe(list);
  expect(list).toEqual(['a', 'b', 'c']);
});

it('names the window after the project and the program', () => {
  expect(windowTitle('shop')).toMatch(/^shop - OwO! Git Agent \(Community\) by OwOTeam v\d+\.\d+\.\d+ \(build dev\)$/);
  expect(windowTitle()).toMatch(/^OwO! Git Agent \(Community\) by OwOTeam/);
});

it('explains only marks that the program understands', () => {
  const rules = readFileSync(join(import.meta.dirname, '../../crates/domain/src/board/title.rs'), 'utf8');
  for (const { stage, marks } of MARKS) {
    for (const mark of marks) {
      const word = `"${mark.toLowerCase().replace('-', '')}"`;
      // The group that knows the word ends with the column it leads to.
      const group = rules.slice(rules.indexOf(word));
      expect(rules, mark).toContain(word);
      expect(group.match(/Stage::(\w+)/)![1]!.toLowerCase(), mark).toBe(stage);
    }
  }
});

it('knows the page of a remote on GitHub, and of nothing else', () => {
  const page = 'https://github.com/ann/my.shop';
  for (const remote of ['git@github.com:ann/my.shop.git', 'https://github.com/ann/my.shop', 'https://me:secret@github.com/ann/my.shop.git', 'ssh://git@github.com/ann/my.shop.git']) {
    expect(gitHubPage(remote), remote).toBe(page);
  }
  for (const remote of ['git@example.com:ann/shop.git', 'https://github.com.evil.org/ann/shop', '/home/ann/shop.git', 'https://github.com/ann', '']) {
    expect(gitHubPage(remote), remote).toBeNull();
  }
});
