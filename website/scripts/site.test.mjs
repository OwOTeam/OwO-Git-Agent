import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { test } from 'node:test';
import { remember, sizeOf, toCelebrate } from '../src/milestones.mjs';
import { before, fromAnswer } from './release.mjs';

const at = (path) => new URL(`../${path}`, import.meta.url);
const texts = Object.fromEntries(['zh-CN', 'en', 'de'].map((l) => [l, JSON.parse(readFileSync(at(`texts/${l}.json`), 'utf8'))]));
const marks = (text) => [...(text.match(/\{+\w+\}+|\|/g) ?? [])].sort();
const files = (folder) => readdirSync(at(folder), { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => `${f.parentPath}/${f.name}`);
const releaseFile = (tag, suffix, size = 200_000_000) => {
  const name = `owo-git-agent-${tag}-${suffix}`;
  return { name, size, browser_download_url: `https://github.com/OwOTeam/OwO-Git-Agent/releases/download/${tag}/${name}` };
};

test('every language says the same things', () => {
  for (const language of ['en', 'de']) {
    assert.deepEqual(Object.keys(texts[language]), Object.keys(texts['zh-CN']));
    for (const [key, text] of Object.entries(texts['zh-CN'])) {
      assert.ok(texts[language][key].trim(), `${language}: ${key} is empty`);
      assert.deepEqual(marks(texts[language][key]), marks(text), `${language}: ${key}`);
    }
  }
});

test('every word in the page and the scripts exists', () => {
  const own = ['lang', 'address', 'origin', 'alternates', 'early', 'texts', 'languages', 'films', 'downloads', 'guide', 'version', 'star', 'locale', 'cover', 'about', 'product', 'film'];
  const used = [...readFileSync(at('template.html'), 'utf8').matchAll(/\{\{([\w.]+)\}\}/g)].map((m) => m[1]).filter((k) => !own.includes(k));
  for (const file of files('src').filter((f) => f.endsWith('.ts'))) used.push(...[...readFileSync(file, 'utf8').matchAll(/\bt\('([\w.]+)'/g)].map((m) => m[1]));
  const toys = [...readFileSync(at('src/scene/office.ts'), 'utf8').matchAll(/toys\.add\('(\w+)'|snackBar\([\w.]+, '(\w+)'/g)].map((m) => `toy.${m[1] ?? `snack.${m[2]}`}`);
  assert.ok(toys.length > 10);
  used.push(...toys, ...['cabinet', 'rack', 'projector'].map((name) => `toy.${name}`));
  for (const key of used) assert.ok(key in texts['zh-CN'], `No text for ${key}`);
});

test('every picture and film is there, in every language and theme, and small', () => {
  const source = readFileSync(at('src/show.ts'), 'utf8'), names = ['solid', 'flat', 'compare', ...source.match(/\.\.\.\[(.*?)\]\.map/)[1].match(/\w+/g)];
  for (const language of Object.keys(texts)) for (const theme of ['light', 'dark']) {
    for (const file of [...names.map((n) => `${n}-${theme}.webp`), ...['plan', 'board', 'ask'].flatMap((n) => [`${n}-${theme}.webp`, `${n}-${theme}.webm`])]) {
      const path = at(`public/shots/${language}/${file}`);
      assert.ok(existsSync(path), `${language}/${file} is missing`);
      assert.ok(statSync(path).size < (file.endsWith('webm') ? 1_500_000 : 160_000), `${language}/${file} is too large`);
    }
  }
});

test('what belongs to a hidden screen is hidden with it', () => {
  // `visibility: visible` shows a part even when the screen round it is hidden. Only the screen itself may say so.
  const rules = files('src').filter((f) => f.endsWith('.css')).flatMap((f) => readFileSync(f, 'utf8').split('}')).filter((rule) => /visibility:\s*visible/.test(rule));
  assert.deepEqual(rules.map((rule) => rule.split('{')[0].trim()), ['.deck .slide.on,.deck .slide.leaving']);
});

test('a menu does not depend on anchors, which put it into the corner in some browsers', () => {
  for (const file of files('src').filter((f) => f.endsWith('.css'))) assert.doesNotMatch(readFileSync(file, 'utf8'), /anchor\(/, file);
});

test('no file grows too long, and nothing comes from elsewhere', () => {
  for (const file of [...files('src'), ...files('scripts')]) {
    const text = readFileSync(file, 'utf8');
    assert.ok(text.split('\n').length <= 400, `${file} has more than 400 lines`);
    assert.doesNotMatch(text, /(src=|import .*|url\()['"]?https?:\/\//, `${file} loads something from another place`);
  }
});

test('reads the published version, and refuses anything strange', () => {
  const tag = 'v1.2.3';
  const answer = { tag_name: tag, assets: [releaseFile(tag, 'x86_64-pc-windows-msvc.zip', 179_706_378), releaseFile(tag, 'x86_64-unknown-linux-gnu.tar.gz')] };
  const about = { stargazers_count: 12 };
  assert.equal(fromAnswer(answer, about).stars, 12);
  assert.throws(() => fromAnswer(answer, { stargazers_count: '<b>' }), /Not a number/);
  assert.deepEqual(fromAnswer(answer, about).packages.map((p) => [p.system, p.megabytes]), [['Windows', 180], ['Linux', 200]]);
  assert.throws(() => fromAnswer({ ...answer, assets: [] }, about), /no package/);
  assert.throws(() => fromAnswer({ ...answer, tag_name: 'v1.2.3"><script>' }, about), /Not a version/);
  assert.throws(() => fromAnswer({ ...answer, assets: answer.assets.map((a) => ({ ...a, browser_download_url: `https://example.com/${a.name}` })) }, about), /Unexpected address/);
});

test('FR-208 uses the published Windows installer when available and the 1.0.0 ZIP otherwise', () => {
  const zip = (tag) => releaseFile(tag, 'x86_64-pc-windows-msvc.zip', 180_000_000);
  const linux = (tag) => releaseFile(tag, 'x86_64-unknown-linux-gnu.tar.gz', 151_000_000);
  const about = { stargazers_count: 12 };
  const old = 'v1.0.0';
  const older = fromAnswer({ tag_name: old, assets: [zip(old), linux(old)] }, about);
  assert.equal(older.packages[0].address, zip(old).browser_download_url);

  const current = 'v1.0.1';
  const installer = releaseFile(current, 'windows-setup.exe', 170_000_000);
  const download = (extra) => fromAnswer({ tag_name: current, assets: [zip(current), linux(current), extra] }, about).packages;
  assert.deepEqual(download(installer), [
    { system: 'Windows', address: installer.browser_download_url, megabytes: 170 },
    { system: 'Linux', address: linux(current).browser_download_url, megabytes: 151 },
  ]);
  assert.equal(download(releaseFile(current, 'windows-setup.exe.minisig'))[0].address, zip(current).browser_download_url);
  assert.equal(download(releaseFile(old, 'windows-setup.exe'))[0].address, zip(current).browser_download_url);
  assert.throws(() => download({ ...installer, browser_download_url: zip(current).browser_download_url }), /Unexpected address/);
});

test('celebrates a round number once for everybody, and no old ones for new visitors', () => {
  const day = (d) => new Date(`2027-01-${d}T12:00:00Z`), built = { stars: 50, since: '2027-01-10' };
  assert.equal(toCelebrate(7, { stars: 0, since: null }, null, day('10')), 0);
  // Somebody who was here before: only what is new, also after a long time.
  assert.equal(toCelebrate(52, built, 40, day('30')), 50);
  assert.equal(toCelebrate(52, built, 50, day('10')), 0);
  // Somebody new: only while it is fresh, or when it happened after the last build.
  assert.equal(toCelebrate(52, built, null, day('12')), 50);
  assert.equal(toCelebrate(52, built, null, day('20')), 0);
  assert.equal(toCelebrate(60, built, null, day('20')), 60);
  assert.deepEqual([10, 50, 60, 100, 150].map(sizeOf), [1, 2, 1, 3, 2]);
  assert.deepEqual(remember(61, built, day('15')), { stars: 60, since: '2027-01-15' });
  assert.deepEqual(remember(49, built, day('15')), built);
  assert.deepEqual(remember(1234, null, day('15')), { stars: 1200, since: null });
});

test('takes nothing strange from the site that is there', async () => {
  const says = (body, ok = true) => before(async () => ({ ok, json: async () => body }));
  assert.deepEqual(await says({ milestone: { stars: 50, since: '2027-01-10' } }), { stars: 50, since: '2027-01-10' });
  for (const body of [{}, { milestone: { stars: '<b>', since: null } }, { milestone: { stars: 50, since: 'soon' } }]) assert.equal(await says(body), null);
  assert.equal(await says({}, false), null);
  assert.equal(await before(async () => { throw new Error('no connection'); }), null);
});

test('a shared link gets its picture, in every language and small enough for WhatsApp', () => {
  for (const language of Object.keys(texts)) {
    const picture = readFileSync(at(`public/cover-${language}.jpg`));
    assert.ok(picture.length < 300_000, `cover-${language}.jpg is too large`);
    // The size stands in the frame header of a JPEG.
    let place = 2;
    while (picture[place + 1] < 0xc0 || picture[place + 1] > 0xc2) place += 2 + picture.readUInt16BE(place + 2);
    assert.deepEqual([picture.readUInt16BE(place + 7), picture.readUInt16BE(place + 5)], [1200, 630]);
    // What is longer is cut off in the list of a search engine.
    assert.ok([...texts[language].title].length <= 65 && [...texts[language].description].length <= 260, language);
  }
});
