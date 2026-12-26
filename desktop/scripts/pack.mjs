/**
 * Builds the shell for the system this runs on, into `out/shell`: Electron with
 * this program in it. `owo-git-agent install --shell out/shell` puts it in place.
 */
import { flipFuses, FuseV1Options, FuseVersion } from '@electron/fuses';
import { packager } from '@electron/packager';
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const assets = join(root, '../crates/app/assets');
const about = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
const arch = process.argv.find((arg) => arg.startsWith('--arch='))?.slice(7) ?? process.arch;
const mac = process.platform === 'darwin';

mkdirSync(join(root, 'assets'), { recursive: true });
cpSync(join(assets, 'icon-256.png'), join(root, 'assets/icon.png'));
const icon = writeIcon();

/** As in `src/name.ts`: Windows shows it in the taskbar and in the task manager. */
const shown = `${about.productName} (Community)`;

const [built] = await packager({
  dir: root,
  out: join(root, 'out/packed'),
  arch,
  overwrite: true,
  asar: true,
  prune: false,
  name: mac ? about.productName : 'owo-git-agent-window',
  executableName: 'owo-git-agent-window',
  // Without it, a pin in the taskbar and the Dock show the sign of Electron.
  icon,
  appBundleId: 'team.owo.git-agent.window',
  appCategoryType: 'public.app-category.developer-tools',
  // At run time it needs nothing but Electron.
  ignore: [/^\/(src|tests|scripts|out|dist-tests|node_modules)(\/|$)/, /^\/(tsconfig|package-lock|README)/],
  win32metadata: { CompanyName: about.author, ProductName: shown, FileDescription: shown },
  quiet: true,
});

const program = mac
  ? join(built, `${about.productName}.app`)
  : join(built, process.platform === 'win32' ? 'owo-git-agent-window.exe' : 'owo-git-agent-window');
// The packager always writes the name of the file there. Before the next step, because that signs it.
if (mac) execFileSync('plutil', ['-replace', 'CFBundleDisplayName', '-string', shown, join(program, 'Contents/Info.plist')]);
// Without these, anybody could use the shell to run other code under its name.
await flipFuses(program, {
  version: FuseVersion.V1,
  resetAdHocDarwinSignature: mac && arch === 'arm64',
  [FuseV1Options.RunAsNode]: false,
  [FuseV1Options.EnableNodeOptionsEnvironmentVariable]: false,
  [FuseV1Options.EnableNodeCliInspectArguments]: false,
  [FuseV1Options.OnlyLoadAppFromAsar]: true,
});

/** One picture in the format of the system, as `install/icon.rs` writes it. Linux takes the PNG. */
function writeIcon() {
  if (process.platform === 'linux') return undefined;
  const png = readFileSync(join(assets, mac ? 'icon-512.png' : 'icon-256.png'));
  const place = join(root, 'assets', mac ? 'icon.icns' : 'icon.ico');
  const head = Buffer.alloc(mac ? 16 : 22);
  if (mac) {
    head.write('icns', 0);
    head.writeUInt32BE(png.length + 16, 4);
    head.write('ic09', 8);
    head.writeUInt32BE(png.length + 8, 12);
  } else {
    // An icon, one picture of 256 pixels (written as 0), one plane, 32 bits.
    [1, 1].forEach((value, at) => head.writeUInt16LE(value, 2 + at * 2));
    [1, 32].forEach((value, at) => head.writeUInt16LE(value, 10 + at * 2));
    head.writeUInt32LE(png.length, 14);
    head.writeUInt32LE(head.length, 18);
  }
  writeFileSync(place, Buffer.concat([head, png]));
  return place;
}

const target = join(root, 'out/shell');
rmSync(target, { recursive: true, force: true });
renameSync(built, target);
rmSync(join(root, 'out/packed'), { recursive: true, force: true });
if (!existsSync(target)) throw new Error('nothing was built');
console.log(target);
