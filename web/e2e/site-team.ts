import { realpathSync } from 'node:fs';
import { result, user, uses } from './atWork';
import { says, starts, steps, teller } from './workshop';
import type { World } from './world';
import type { Shot } from './site-scenes';

/** The same set of desks and relationships in Flat and 3D, with only the sample words localized. */
export function team(world: World, shot: Shot) {
  const name = shot.words('云端笔记', 'cloud-notes');
  const lead = shot.words('云端笔记 2.0', 'Cloud Notes 2.0');
  const repo = world.repo(name);
  repo.write('src/notes.ts', 'export const notes = [];\n');
  repo.commit(shot.words('记下第一条笔记', 'Save the first note'));
  const talk = teller(world, realpathSync(repo.path));
  const links = shot.words('分享笔记', 'Share a note');
  const search = shot.words('整理搜索结果', 'Sort search results');
  const icons = shot.words('绘制工具栏图标', 'Draw toolbar icons');
  const print = shot.words('打印笔记', 'Print a note');
  const question = shot.words('打印时日期放在哪里？', 'Where should the date go on a printout?');
  talk('lead', {
    title: `[WIP-PM] ${lead}`,
    is: 'idle',
    lines: [
      user(104, shot.words('把笔记应用更新到 2.0。', 'Get the notes app ready for version 2.0.')),
      uses(103, 'lead-plan', 'TodoWrite', steps(1, links, search, icons, print)),
      result(103, 'lead-plan', 'ok'),
      ...starts(101, 's-links', links, links),
      ...starts(100, 's-search', search, search),
      ...starts(99, 's-icons', icons, icons),
      ...starts(98, 's-print', print, print),
      says(17, 'lead-status', shot.words('分享已经就绪，其余功能正在收尾。', 'Sharing is ready, and the rest is underway.')),
    ],
  });
  talk('links', {
    title: `[done-Dev] ${links}`,
    lines: [user(100, links), says(28, 'links-done', shot.words('分享链接一周后到期。', 'The share link expires after a week.'))],
  });
  talk('search', {
    title: `[WIP-Dev] ${search}`,
    is: 'busy',
    lines: [
      user(99, search),
      uses(92, 'search-plan', 'TodoWrite', steps(1, shot.words('按日期排序', 'Sort by date'), shot.words('记住上次选择', 'Remember the last choice'))),
      result(92, 'search-plan', 'ok'),
      uses(2, 'search-work', 'Read', { file_path: 'src/notes.ts' }),
    ],
  });
  talk('icons', {
    title: `[review-Design] ${icons}`,
    lines: [user(98, icons), says(11, 'icons-ready', shot.words('四个图标已画好，请看一下。', 'Four icons are ready for review.'))],
  });
  talk('print', {
    title: `[WIP-Dev] ${print}`,
    is: 'idle',
    lines: [
      user(97, print),
      uses(4, 'print-question', 'AskUserQuestion', {
        questions: [{
          question,
          header: print,
          multiSelect: false,
          options: [
            { label: shot.words('页首', 'Header'), description: shot.words('靠近标题', 'Next to the title') },
            { label: shot.words('页底', 'Footer'), description: shot.words('靠近页码', 'Next to the page number') },
          ],
        }],
      }),
    ],
  });
  return { repo, lead, waiting: print };
}
