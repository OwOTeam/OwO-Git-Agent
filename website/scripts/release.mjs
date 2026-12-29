// Asks GitHub for the newest published version, so that nobody has to write its number and links into the page.
// Without a connection the last answer stays, which is in Git.
import { readFile, writeFile } from 'node:fs/promises';

const FILE = new URL('../release.json', import.meta.url);
const SYSTEMS = [['Windows', /x86_64-pc-windows-msvc\.zip$/], ['Linux', /x86_64-unknown-linux-gnu\.tar\.gz$/]];

export function fromAnswer(answer) {
  const packages = SYSTEMS.map(([system, name]) => {
    const file = answer.assets.find((a) => name.test(a.name));
    if (!file) throw new Error(`${answer.tag_name} has no package for ${system}`);
    if (!file.browser_download_url.startsWith('https://github.com/OwOTeam/OwO-Git-Agent/releases/download/')) throw new Error(`Unexpected address: ${file.browser_download_url}`);
    return { system, address: file.browser_download_url, megabytes: Math.round(file.size / 1e6) };
  });
  const version = answer.tag_name.replace(/^v/, '');
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`Not a version: ${answer.tag_name}`);
  return { version, packages };
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].split('/').pop())) {
  try {
    const token = process.env.GITHUB_TOKEN, headers = { accept: 'application/vnd.github+json', 'user-agent': 'website-build', ...(token && { authorization: `Bearer ${token}` }) };
    const answer = await fetch('https://api.github.com/repos/OwOTeam/OwO-Git-Agent/releases/latest', { headers, signal: AbortSignal.timeout(15_000) });
    if (!answer.ok) throw new Error(`GitHub answers ${answer.status}`);
    const release = fromAnswer(await answer.json());
    await writeFile(FILE, `${JSON.stringify(release, null, 2)}\n`);
    console.log(`Version ${release.version}`);
  } catch (error) {
    // When it is published, an old number must not go out unnoticed.
    if (process.env.CI) throw error;
    console.warn(`${error.message}. The page keeps ${JSON.parse(await readFile(FILE, 'utf8')).version}.`);
  }
}
