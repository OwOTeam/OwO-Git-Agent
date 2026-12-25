import { execFileSync } from 'node:child_process';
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

/** Like `shop`, and the submodule is there. */
export function used(world: World) {
  const shown = shop(world);
  download(world, shown.repo.path);
  return shown;
}

/** Git reads `ann/icons.git` from a folder of this test. */
export function download(world: World, folder: string) {
  const env = { ...process.env, GIT_CONFIG_GLOBAL: join(world.folder, 'gitconfig'), GIT_ALLOW_PROTOCOL: 'ssh' };
  execFileSync('git', ['submodule', '--quiet', 'update', '--init'], { cwd: folder, env });
  // A clone does not know who works in it, and the name of the computer's user is none of our business.
  const inside = new Repo(join(folder, PLACE));
  for (const [name, value] of [['user.name', 'Ann'], ['user.email', 'ann@example.com'], ['commit.gpgsign', 'false']]) inside.git('config', name!, value!);
}

/** The project can be pushed, and needs a commit of the submodule that is only here. */
export function unpushed(world: World) {
  const shown = used(world);
  const { repo, inside } = shown;
  const remote = `${world.folder}/shop.git`;
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('remote', 'set-url', 'origin', remote);
  repo.git('fetch', '-q', '--no-recurse-submodules');
  repo.git('branch', '-q', '--set-upstream-to=origin/main', 'main');
  inside.git('switch', '-q', '-c', 'mine');
  inside.write('icon.txt', 'mine\n');
  inside.commit('feat: my icons');
  repo.git('add', PLACE);
  repo.git('commit', '-q', '-m', 'feat: use my icons');
  return shown;
}

/** Both branches note a commit of their own, and are being merged. */
export function parted(world: World) {
  const shown = used(world);
  const { repo, versions, inside } = shown;
  const save = (name: string) => {
    inside.git('switch', '-q', '-c', name, versions[0]!);
    inside.write(`${name}.txt`, `${name}\n`);
    inside.commit(`feat: ${name}`);
    return inside.git('rev-parse', 'HEAD');
  };
  const theirs = save('right');
  const ours = save('left');
  repo.git('switch', '-q', '-c', 'other');
  moved(repo, theirs);
  repo.git('switch', '-q', 'main');
  moved(repo, ours);
  try {
    repo.git('merge', '-q', 'other');
  } catch {
    // Conflicts are the point.
  }
  return { ...shown, ours, theirs };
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
