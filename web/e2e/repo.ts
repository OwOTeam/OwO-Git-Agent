import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { devNull } from 'node:os';
import { dirname, join } from 'node:path';

/** A real repository. */
export class Repo {
  constructor(readonly path: string) {}

  static create(path: string) {
    mkdirSync(path, { recursive: true });
    const repo = new Repo(path);
    repo.git('init', '-q', '-b', 'main');
    repo.git('config', 'user.name', 'Ann');
    repo.git('config', 'user.email', 'ann@example.com');
    repo.git('config', 'commit.gpgsign', 'false');
    return repo;
  }

  git(...args: string[]) {
    // Independent of the settings of whoever runs the tests, such as signing.
    // Looking must not lock the index, or the program finds it in use.
    // Without a name, Git takes the one of the account, but not on every computer.
    const guess = { GIT_CONFIG_COUNT: '1', GIT_CONFIG_KEY_0: 'user.useConfigOnly', GIT_CONFIG_VALUE_0: 'true' };
    const env = { ...process.env, ...guess, GIT_CONFIG_GLOBAL: devNull, GIT_OPTIONAL_LOCKS: '0' };
    return execFileSync('git', args, { cwd: this.path, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], env }).trim();
  }

  write(file: string, text: string) {
    mkdirSync(dirname(join(this.path, file)), { recursive: true });
    writeFileSync(join(this.path, file), text);
  }

  read(file: string) {
    return readFileSync(join(this.path, file), 'utf8');
  }

  commit(subject: string) {
    this.git('add', '--all');
    this.git('commit', '-q', '-m', subject);
  }
}
