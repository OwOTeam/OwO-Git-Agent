import { hosted, signedIn } from './hub';
import type { Repo, World } from './world';

/** `main` on GitHub, with a branch next to it. */
export function shop(world: World): { repo: Repo; bare: Repo } {
  signedIn(world);
  const bare = hosted(world, 'shop');
  const repo = world.repo('shop');
  repo.write('menu.txt', 'one\n');
  repo.commit('feat: a menu');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  repo.git('push', '-q', bare.path, 'main', 'main:topic');
  repo.git('fetch', '-q', bare.path, 'main:refs/remotes/origin/main', 'topic:refs/remotes/origin/topic');
  repo.git('branch', '-q', '--set-upstream-to=origin/main');
  return { repo, bare };
}
