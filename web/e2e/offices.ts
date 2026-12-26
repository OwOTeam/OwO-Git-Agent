import { realpathSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { ago, result, user, uses, write } from './atWork';
import { reads, says, showDesks, starts, steps, teller, told, workshop, type Talk } from './workshop';
import { open, type World } from './world';

/** Two texts belong together if they begin with the same words, and there are enough of them. */
const task = (name: string) => `${name}: please take over this part of the notepad, and say when it is done.`;
const work = (from: number, to: number, id: string, name: string): object[] => [user(from, told(task(name))), ...reads(from - 1, to, id)];

/** Somebody at work with Codex. */
function codex(world: World, cwd: string, id: string, request: string, from: number) {
  const event = (at: number, type: string, payload: object) => ({ timestamp: ago(at), type, payload });
  const said = event(from, 'response_item', { type: 'message', role: 'user', content: [{ type: 'input_text', text: request }] });
  const does = (at: number) => [
    event(at, 'response_item', { type: 'function_call', name: 'exec_command', call_id: `x${at}`, arguments: JSON.stringify({ cmd: 'cat src/notes.ts' }) }),
    event(at, 'response_item', { type: 'function_call_output', call_id: `x${at}`, output: 'ok' }),
  ];
  const steps = Array.from({ length: Math.floor(from / 2) }, (_, at) => from - 1 - at * 2).flatMap(does);
  write(join(world.folder, 'home/agents/codex/sessions', ...ago(from).slice(0, 10).split('-'), `rollout-${id}.jsonl`), [event(from, 'session_meta', { id, cwd }), said, ...steps]);
}

/**
 * Three teams at work at the same time, a fourth one that rests, and two who
 * work alone: 14 people with a desk of their own. `isFull` adds a fourth team
 * and as many members as fit, so that there is not enough room for all names.
 */
export function offices(world: World, isFull = false) {
  const repo = workshop(world);
  const cwd = realpathSync(repo.path);
  const talk = teller(world, cwd);
  const lead = (id: string, title: string, from: number, members: [string, string][], to: number, is?: Talk['is']) =>
    talk(id, {
      title,
      is,
      lines: [
        user(from, 'Take care of this part, with a team of your own'),
        uses(from - 1, `${id}t`, 'TodoWrite', steps(1, 'Plan', 'Build', 'Try it', 'Hand it in')),
        result(from - 1, `${id}t`, 'ok'),
        ...members.flatMap(([member, name], at) => starts(from - 2 - at, `s-${member}`, name, task(name))),
        ...reads(from - 10, to, `${id}r`),
      ],
    });

  /** More members for a team. */
  const crowd = (team: string, from: number, ...names: string[]) => {
    if (!isFull) return [];
    names.forEach((name, at) => talk(`${team}${at}`, { title: `[WIP-Dev] ${name}`, is: 'busy', lines: work(from - at, 1 + at, `${team}${at}w`, name) }));
    return names.map((name, at): [string, string] => [`${team}${at}`, name]);
  };

  lead('phones', '[WIP-PM] Notepad for phones', 100, [['small', 'Small screens'], ['trains', 'Notes without a network'], ...crowd('ph', 90, 'Large letters', 'Share with a finger', 'Save the battery', 'Dark screens')], 2, 'busy');
  talk('small', { title: '[WIP-Dev] Small screens', is: 'busy', lines: [...work(96, 2, 'sm', 'Small screens'), uses(1, 'sm9', 'Edit', { file_path: '/x/src/small.ts' })] });
  talk('trains', { title: '[done-Dev] Notes without a network', lines: [...work(94, 40, 'tr', 'Notes without a network'), says(38, 'tr9', 'Notes can be written on a train now.')] });

  lead('website', '[WIP-PM] Website of the notepad', 70, [['front', 'Front page'], ...crowd('we', 60, 'Questions and answers', 'Pictures of the notepad', 'Pages in German', 'Search on the website', 'News of the month')], 3, 'busy');
  talk('front', { title: '[WIP-Design] Front page', is: 'busy', lines: work(66, 1, 'fr', 'Front page') });

  lead('archive', '[done-PM] Read the old files', 170, [['formats', 'Old formats']], 130);
  talk('formats', { title: '[done-Dev] Old formats', lines: [...work(166, 128, 'fo', 'Old formats'), says(126, 'fo9', 'All of them can be read.')] });
  if (isFull) lead('printing', '[WIP-PM] Print shop for notes', 80, crowd('pr', 75, 'Paper sizes', 'Print two pages on one', 'Colours on paper', 'Save as a file', 'Preview of a page', 'Print from a phone'), 2, 'busy');
  codex(world, cwd, 'words', 'Count the words of a note', 31);
  return repo;
}

export async function showOffices(page: Page, world: World, language: 'de' | 'en' | 'zh-CN' = 'en', view: 'flat' | 'solid' | null = 'solid', isFull = false) {
  const repo = offices(world, isFull);
  await open(page, world, [repo]);
  await showDesks(page, language, view);
  return repo;
}
