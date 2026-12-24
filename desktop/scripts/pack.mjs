/**
 * Builds the shell for the system this runs on, into `out/shell`: Electron with
 * this program in it. `owo-git-agent install --shell out/shell` puts it in place.
 */
import { flipFuses, FuseV1Options, FuseVersion } from '@electron/fuses';
import { packager } from '@electron/packager';
import { cpSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const assets = join(root, '../crates/app/assets');
const about = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
const arch = process.argv.find((arg) => arg.startsWith('--arch='))?.slice(7) ?? process.arch;
const mac = process.platform === 'darwin';

mkdirSync(join(root, 'assets'), { recursive: true });
cpSync(join(assets, 'icon-256.png'), join(root, 'assets/icon.png'));

const [built] = await packager({
  dir: root,
  out: join(root, 'out/packed'),
  arch,
  overwrite: true,
  asar: true,
  prune: false,
  name: mac ? about.productName : 'owo-git-agent-window',
  executableName: 'owo-git-agent-window',
  appBundleId: 'team.owo.git-agent.window',
  appCategoryType: 'public.app-category.developer-tools',
  // At run time it needs nothing but Electron.
  ignore: [/^\/(src|tests|scripts|out|dist-tests|node_modules)(\/|$)/, /^\/(tsconfig|package-lock|README)/],
  win32metadata: { CompanyName: about.author, ProductName: about.productName, FileDescription: about.productName },
  quiet: true,
});

const program = mac
  ? join(built, `${about.productName}.app`)
  : join(built, process.platform === 'win32' ? 'owo-git-agent-window.exe' : 'owo-git-agent-window');
// Without these, anybody could use the shell to run other code under its name.
await flipFuses(program, {
  version: FuseVersion.V1,
  resetAdHocDarwinSignature: mac && arch === 'arm64',
  [FuseV1Options.RunAsNode]: false,
  [FuseV1Options.EnableNodeOptionsEnvironmentVariable]: false,
  [FuseV1Options.EnableNodeCliInspectArguments]: false,
  [FuseV1Options.OnlyLoadAppFromAsar]: true,
});

const target = join(root, 'out/shell');
rmSync(target, { recursive: true, force: true });
renameSync(built, target);
rmSync(join(root, 'out/packed'), { recursive: true, force: true });
if (!existsSync(target)) throw new Error('nothing was built');
console.log(target);
