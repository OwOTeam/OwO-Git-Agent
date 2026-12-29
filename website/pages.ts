import { existsSync, readFileSync } from 'node:fs';
import type { Plugin } from 'vite';

/** Where the site is. The same name stands in the settings of GitHub Pages. */
const ORIGIN = 'https://agent.owoserver.com';
const PRODUCT = 'https://service.owoserver.com/products/agent';
// A visitor whose language is not here reads English, so English is at the root.
const LANGUAGES = { en: { path: '/', name: 'English' }, 'zh-CN': { path: '/zh/', name: '简体中文' }, de: { path: '/de/', name: 'Deutsch' } };
type Language = keyof typeof LANGUAGES;
interface Release { version: string; stars: number; milestone: { stars: number; since: string | null }; packages: { system: string; address: string; megabytes: number }[] }

const read = (name: string) => readFileSync(new URL(name, import.meta.url), 'utf8');
const plain = (text: string) => text.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

/** Runs before anything is painted: the sky for the hour, and the language of the visitor on the first visit. */
const early = (language: Language) => `(()=>{const r=document.documentElement,get=k=>{try{return localStorage.getItem(k)}catch{return null}};
window.daytime={at(){const h=new Date().getHours();return h<5||h>=20?'night':h<8?'dawn':h<17?'day':'dusk'},kept(){const k=get('sky');return ['dawn','day','dusk','night'].includes(k)?k:null},wear(n){r.dataset.sky=n;r.dataset.theme=n==='dusk'||n==='night'?'dark':'light'}};
daytime.wear(daytime.kept()??daytime.at());
${language === 'en' ? `const kept=get('language'),want=kept??(navigator.languages??[navigator.language]).map(l=>l.slice(0,2)).find(l=>['en','zh','de'].includes(l));if(location.pathname==='/'&&(want==='zh'||want==='de'))location.replace('/'+want+'/'+location.hash)` : ''}})()`;

function page(language: Language) {
  const texts = JSON.parse(read(`texts/${language}.json`)) as Record<string, string>;
  const release = JSON.parse(read('release.json')) as Release, shots = `/shots/${language}`;
  const film = (name: string, to: string) => `<figure data-film="${name}"><div class="frame"><video muted loop playsinline preload="none" width="1360" height="860" aria-label="${plain(texts[`git.${name}_alt`])}"></video><a class="btn act" href="#${to}">${texts['git.try']}</a></div></figure>`;
  const filled: Record<string, string> = {
    lang: language, address: ORIGIN + LANGUAGES[language].path, origin: ORIGIN, version: release.version, early: early(language), shots,
    texts: JSON.stringify(Object.fromEntries(Object.entries(texts).map(([k, v]) => [k, v.replaceAll('{{version}}', release.version)]))).replaceAll('<', '\\u003c'),
    alternates: [...Object.entries(LANGUAGES).map(([l, { path }]) => [l, path]), ['x-default', '/']].map(([l, path]) => `<link rel="alternate" hreflang="${l}" href="${ORIGIN}${path}">`).join('\n'),
    languages: Object.entries(LANGUAGES).map(([l, { path, name }]) => `<a href="${path}" lang="${l}" hreflang="${l}"${l === language ? ' aria-current="true"' : ''}>${name}</a>`).join(''),
    films: film('plan', 'rehearse') + film('board', 'board') + film('ask', 'ask'),
    downloads: release.packages.map((p, i) => `<a class="btn${i ? '' : ' main'}" data-system="${p.system}" href="${p.address}"><span>${p.system}<small>${texts['get.bits']} · ${p.megabytes} MB</small></span></a>`).join(''),
    locale: { en: 'en_US', 'zh-CN': 'zh_CN', de: 'de_DE' }[language], cover: `${ORIGIN}/cover-${language}.jpg`,
    // The same film as on the product page. There is none in German.
    product: PRODUCT, film: `https://service.owoserver.com/video/agent-${language === 'zh-CN' ? 'zh' : 'en'}.mp4`,
    // What a search engine may show beside the link. Only facts that the page itself says.
    about: JSON.stringify({
      '@context': 'https://schema.org', '@type': 'SoftwareApplication', name: 'OwO! Git Agent', url: ORIGIN + LANGUAGES[language].path, description: texts.description, inLanguage: language,
      applicationCategory: 'DeveloperApplication', operatingSystem: release.packages.map((p) => p.system).join(', '), softwareVersion: release.version, isAccessibleForFree: true,
      license: 'https://www.gnu.org/licenses/agpl-3.0.html', downloadUrl: 'https://github.com/OwOTeam/OwO-Git-Agent/releases/latest', image: `${ORIGIN}/cover-${language}.jpg`, screenshot: `${ORIGIN}/shots/${language}/solid-light.webp`,
      offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' }, author: { '@type': 'Organization', name: 'OwOTeam', url: 'https://github.com/OwOTeam' }, sameAs: ['https://github.com/OwOTeam/OwO-Git-Agent'],
    }).replaceAll('<', '\\u003c'),
    // The words come with the script. Without it, this is a plain link.
    star: `<a class="tag" id="star" href="https://github.com/OwOTeam/OwO-Git-Agent" aria-haspopup="dialog" data-built="${plain(JSON.stringify({ stars: release.stars, milestone: release.milestone }))}"><b>★ GitHub</b><span>${plain(texts['star.text'])}</span></a>`,
    guide: `https://github.com/OwOTeam/OwO-Git-Agent/wiki${language === 'zh-CN' ? '/Home.zh' : ''}`,
  };
  /** A title may break at `|`, and nowhere else if there is room. */
  const breaks = (text: string) => plain(text).split('|').map((part) => `<span class="ph">${part.trim()}</span>${part.endsWith(' ') ? ' ' : '<wbr>'}`).join('');
  const once = (html: string) => html.replace(/\{\{([\w.]+)\}\}/g, (_, key: string) => {
    if (key in filled) return filled[key];
    if (!(key in texts)) throw new Error(`${language}: no text for ${key}`);
    return texts[key].includes('|') ? breaks(texts[key]) : plain(texts[key]);
  });
  return once(once(read('template.html')));
}

/** Every language is a page of its own, so that search engines and people without scripts can read it. */
export function pages(): Plugin {
  const languageOf = (path: string): Language | undefined => ({ '/index.html': 'en', '/zh/index.html': 'zh-CN', '/de/index.html': 'de' } as const)[path];
  return {
    name: 'pages',
    // The next build reads this to know which milestone was there before.
    generateBundle() { const { stars, milestone } = JSON.parse(read('release.json')) as Release; this.emitFile({ type: 'asset', fileName: 'stars.json', source: JSON.stringify({ stars, milestone }) });
      const all = Object.entries(LANGUAGES), others = [...all.map(([l, { path }]) => [l, path]), ['x-default', '/']].map(([l, path]) => `<xhtml:link rel="alternate" hreflang="${l}" href="${ORIGIN}${path}"/>`).join('');
      this.emitFile({ type: 'asset', fileName: 'sitemap.xml', source: `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">${all.map(([, { path }]) => `<url><loc>${ORIGIN}${path}</loc>${others}</url>`).join('')}</urlset>\n` });
      this.emitFile({ type: 'asset', fileName: 'robots.txt', source: `User-agent: *\nAllow: /\n\nSitemap: ${ORIGIN}/sitemap.xml\n` });
    },
    transformIndexHtml: { order: 'pre', handler: (html, { path }) => { const language = languageOf(path); return language ? page(language) : html; } },
    configureServer(server) { for (const file of ['template.html', 'texts', 'release.json']) if (existsSync(new URL(file, import.meta.url))) server.watcher.add(new URL(file, import.meta.url).pathname); },
    handleHotUpdate({ file, server }) { if (/template\.html|texts\/|release\.json/.test(file)) server.ws.send({ type: 'full-reload' }); },
  };
}
