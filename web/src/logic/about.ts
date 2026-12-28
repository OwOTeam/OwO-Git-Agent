import { useState } from 'react';
import { later } from '../lib/later';
import { useResource } from '../lib/useResource';

export const REPOSITORY = 'https://github.com/OwOTeam/OwO-Git-Agent';
export const DONATE = 'https://buymeacoffee.com/hanskijay';

/** What the developer shows on their own page on GitHub. Only that belongs here. */
export const DEVELOPER = {
  name: 'HanskiJay',
  login: 'Tommy131',
  motto: 'Use a Hammer to create the world.',
  email: 'support@owoblog.com',
  links: [
    { id: 'blog', text: 'hanskijay.dev', url: 'https://hanskijay.dev' },
    { id: 'github', text: 'Tommy131', url: 'https://github.com/Tommy131' },
    { id: 'instagram', text: '@jay.jay2045', url: 'https://www.instagram.com/jay.jay2045' },
    { id: 'team', text: 'OwOTeam', url: 'https://github.com/OwOTeam' },
    { id: 'services', text: 'service.owoserver.com', url: 'https://service.owoserver.com' },
  ],
  works: [
    { id: 'recorder', name: 'OwO! Recorder', url: 'https://record.owoserver.com' },
    { id: 'travel', name: 'OwO! TravelAI', url: 'https://travelai.owoserver.com' },
    { id: 'deployer', name: 'OwO! WinDeployer', url: 'https://github.com/Tommy131/OwO-WinDeployer' },
    { id: 'flight', name: 'OwO! FlightAssistant', url: 'https://github.com/Tommy131/OwO-FlightAssistant' },
  ],
} as const;

/** Software of others. The list is written by `scripts/third_party.py`. */
export interface Component {
  name: string;
  version: string;
  license: string;
  url: string;
  part: string;
}

interface ThirdParty {
  tools: Record<string, string>;
  direct: Component[];
  indirect: Component[];
}

/** What the program is built with. A name with a sign is looked up in the list. */
export const STACK: { id: string; items: [label: string, name?: string][] }[] = [
  { id: 'service', items: [['Rust', 'rust'], ['Tokio', 'tokio'], ['axum', 'axum'], ['serde', 'serde'], ['clap', 'clap'], ['reqwest', 'reqwest']] },
  { id: 'interface', items: [['TypeScript', 'typescript'], ['React', 'react'], ['Vite', 'vite'], ['CodeMirror', '@codemirror/view'], ['xterm.js', '@xterm/xterm'], ['PDF.js', 'pdfjs-dist'], ['maxGraph', '@maxgraph/core']] },
  { id: 'window', items: [['Electron', 'electron']] },
  { id: 'ai', items: [['Claude SDK', 'anthropic'], ['OpenAI Responses API'], ['Chat Completions'], ['Model Context Protocol']] },
  { id: 'tests', items: [['cargo test'], ['Vitest', 'vitest'], ['Playwright', 'playwright'], ['axe-core'], ['GitHub Actions']] },
];

export function useAbout() {
  // Long, and only needed here.
  const list = useResource('third-party', async () => {
    const { default: found } = await later(() => import('../lib/third-party.json'));
    return found as ThirdParty;
  });
  const [asked, setAsked] = useState(false);
  const license = useResource(asked ? 'license' : null, async () => {
    // What the author adds to the licence, then the licence itself.
    const [added, whole] = await Promise.all([later(() => import('../../../NOTICE?raw')), later(() => import('../../../LICENSE?raw'))]);
    return `${added.default}\n\n${whole.default}`;
  });
  const { data } = list;
  const version = (name: string) => data?.tools[name] ?? data?.direct.find((item) => item.name === name)?.version;
  return {
    list,
    stack: STACK.map(({ id, items }) => ({
      id,
      items: items.map(([label, name]) => ({ label, version: name && version(name)?.replace(/\+.*/, '') })),
    })),
    license,
    readLicense: () => setAsked(true),
  };
}
