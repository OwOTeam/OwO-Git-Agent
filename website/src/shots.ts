import { isDark } from './daytime';

const folder = `/shots/${document.documentElement.lang}`;
/** The picture or film of this name, in the language and the theme of the page. */
export const shot = (name: string, kind: 'webp' | 'webm' = 'webp') => `${folder}/${name}-${isDark() ? 'dark' : 'light'}.${kind}`;
