// Asks GitHub for the newest published version and the number of stars, so that nobody has to write them into the page.
// The page asks for the stars again on every visit. This number is for when GitHub does not answer.
// Without a connection the last answer stays, which is in Git.
import { readFile, writeFile } from 'node:fs/promises';
import { remember } from '../src/milestones.mjs';

const FILE = new URL('../release.json', import.meta.url);
const LIVE = 'https://agent.owoserver.com/stars.json';
const DOWNLOADS = 'https://github.com/OwOTeam/OwO-Git-Agent/releases/download/';

/** The milestone that the site already knows. Losing it only means that one show is not repeated for new visitors. */
export async function before(load = fetch) {
  try {
    const answer = await load(LIVE, { signal: AbortSignal.timeout(10_000) });
    const { stars, since } = answer.ok ? (await answer.json()).milestone : {};
    return Number.isInteger(stars) && stars >= 0 && (since === null || /^\d{4}-\d\d-\d\d$/.test(since)) ? { stars, since } : null;
  } catch { return null; }
}

export function fromAnswer(answer, about) {
  const stars = about.stargazers_count;
  if (!Number.isInteger(stars) || stars < 0) throw new Error(`Not a number of stars: ${stars}`);
  const version = answer.tag_name.replace(/^v/, '');
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`Not a version: ${answer.tag_name}`);

  const asset = (suffix) => answer.assets.find((file) => file.name === `owo-git-agent-v${version}-${suffix}`);
  const windows = asset('windows-setup.exe') ?? asset('x86_64-pc-windows-msvc.zip');
  const linux = asset('x86_64-unknown-linux-gnu.tar.gz');
  const packages = [['Windows', windows], ['Linux', linux]].map(([system, file]) => {
    if (!file) throw new Error(`${answer.tag_name} has no package for ${system}`);
    if (file.browser_download_url !== `${DOWNLOADS}${answer.tag_name}/${file.name}`) throw new Error(`Unexpected address: ${file.browser_download_url}`);
    return { system, address: file.browser_download_url, megabytes: Math.round(file.size / 1e6) };
  });
  return { version, stars, packages };
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].split('/').pop())) {
  try {
    const token = process.env.GITHUB_TOKEN, headers = { accept: 'application/vnd.github+json', 'user-agent': 'website-build', ...(token && { authorization: `Bearer ${token}` }) };
    const ask = async (path) => {
      const answer = await fetch(`https://api.github.com/repos/OwOTeam/OwO-Git-Agent${path}`, { headers, signal: AbortSignal.timeout(15_000) });
      if (!answer.ok) throw new Error(`GitHub answers ${answer.status}`);
      return answer.json();
    };
    const release = fromAnswer(...await Promise.all([ask('/releases/latest'), ask('')]));
    release.milestone = remember(release.stars, await before(), new Date());
    await writeFile(FILE, `${JSON.stringify(release, null, 2)}\n`);
    console.log(`Version ${release.version}, ${release.stars} stars`);
  } catch (error) {
    // When it is published, an old number must not go out unnoticed. The site that is there stays, with the last good one.
    if (process.env.CI) throw error;
    console.warn(`${error.message}. The page keeps ${JSON.parse(await readFile(FILE, 'utf8')).version}.`);
  }
}
