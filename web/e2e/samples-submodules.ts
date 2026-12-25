import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { hosted } from './hub';
import { Repo, type World } from './world';

export const PLACE = 'libs/图 标';

/** A project with a submodule on a server. It has three versions, and nobody has downloaded it. */
export function shop(world: World) {
  const icons = hosted(world, 'icons');
  icons.git('config', 'core.bare', 'false');
  const versions = [1, 2, 3].map((number) => {
    icons.write('icon.txt', `version ${number}\n`);
    icons.commit(`feat: version ${number}`);
    return icons.git('rev-parse', 'HEAD');
  });
  icons.git('config', 'core.bare', 'true');
  const repo = world.repo('shop');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  repo.write('menu.txt', 'soup\n');
  repo.commit('feat: start');
  declare(repo, 'icons', PLACE, '../icons.git');
  note(repo, PLACE, versions[0]!);
  repo.git('commit', '-q', '-m', 'feat: use the icons');
  return { repo, versions, inside: new Repo(join(repo.path, PLACE)) };
}

export function declare(repo: Repo, name: string, path: string, url: string) {
  repo.git('config', '--file', '.gitmodules', `submodule.${name}.path`, path);
  repo.git('config', '--file', '.gitmodules', `submodule.${name}.url`, url);
  repo.git('add', '.gitmodules');
  // Git makes the folder when it clones a project, and leaves it empty.
  mkdirSync(join(repo.path, path), { recursive: true });
}

/** What a pull of a newer project does, too. */
export function note(repo: Repo, path: string, commit: string) {
  repo.git('update-index', '--add', '--cacheinfo', `160000,${commit},${path}`);
}

export function moved(repo: Repo, commit: string) {
  note(repo, PLACE, commit);
  repo.git('commit', '-q', '-m', `chore: icons at ${commit.slice(0, 8)}`);
}
