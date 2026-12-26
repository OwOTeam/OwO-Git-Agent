import { realpathSync } from 'node:fs';
import type { Page } from '@playwright/test';
import { result, user, uses } from './atWork';
import { reads, says, showDesks, starts, steps, teller, told, workshop, type Talk } from './workshop';
import { open, type World } from './world';

const work = (from: number, to: number, id: string, task: string): object[] => [user(from, told(task)), ...reads(from - 1, to, id)];

/**
 * Three teams at work at the same time, a fourth one that rests, and one who
 * works alone: 14 people with a desk of their own.
 */
export function offices(world: World) {
  const repo = workshop(world);
  const talk = teller(world, realpathSync(repo.path));
  const lead = (id: string, title: string, from: number, members: [string, string][], to: number, is?: Talk['is']) =>
    talk(id, {
      title,
      is,
      lines: [
        user(from, 'Take care of this part, with a team of your own'),
        uses(from - 1, `${id}t`, 'TodoWrite', steps(1, 'Plan', 'Build', 'Try it', 'Hand it in')),
        result(from - 1, `${id}t`, 'ok'),
        ...members.flatMap(([member, name], at) => starts(from - 2 - at, `s-${member}`, name, `Please take over: ${name}`)),
        ...reads(from - 10, to, `${id}r`),
      ],
    });

  lead('phones', '[WIP-PM] Notepad for phones', 100, [['small', 'Small screens'], ['touch', 'Fingers instead of a mouse'], ['trains', 'Notes without a network']], 2, 'busy');
  talk('small', { title: '[WIP-Dev] Small screens', is: 'busy', lines: [...work(96, 2, 'sm', 'Please take over: Small screens'), uses(1, 'sm9', 'Edit', { file_path: '/x/src/small.ts' })] });
  talk('touch', { title: '[WIP-Dev] Fingers instead of a mouse', is: 'busy', lines: work(95, 1, 'to', 'Please take over: Fingers instead of a mouse') });
  talk('trains', { title: '[done-Dev] Notes without a network', lines: [...work(94, 40, 'tr', 'Please take over: Notes without a network'), says(38, 'tr9', 'Notes can be written on a train now.')] });

  lead('website', '[WIP-PM] Website of the notepad', 70, [['front', 'Front page']], 3, 'busy');
  talk('front', { title: '[WIP-Design] Front page', is: 'busy', lines: work(66, 1, 'fr', 'Please take over: Front page') });

  lead('archive', '[done-PM] Read the old files', 170, [['formats', 'Old formats']], 130);
  talk('formats', { title: '[done-Dev] Old formats', lines: [...work(166, 128, 'fo', 'Please take over: Old formats'), says(126, 'fo9', 'All of them can be read.')] });
  return repo;
}

export async function showOffices(page: Page, world: World, language: 'de' | 'en' | 'zh-CN' = 'en', view: 'flat' | 'solid' | null = 'solid') {
  const repo = offices(world);
  await open(page, world, [repo]);
  await showDesks(page, language, view);
  return repo;
}
