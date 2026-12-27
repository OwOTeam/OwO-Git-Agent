const platform = (navigator as { userAgentData?: { platform: string } }).userAgentData?.platform ?? navigator.platform;

/** Macs use other keys and other names for them. */
export const isMac = /mac/i.test(platform);

/** Not "Darwin". */
export const isWindows = /^win/i.test(platform);

/** The key that starts commands: ⌘ on a Mac, Ctrl elsewhere. */
export const hasCommandKey = (event: { metaKey: boolean; ctrlKey: boolean }) =>
  isMac ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;

/** `shortcut('K')` is `⌘K` or `Ctrl+K`. */
export function shortcut(key: string, mac = isMac): string {
  const name = mac && key === 'Enter' ? '↩' : key;
  return mac ? `⌘${name}` : `Ctrl+${name}`;
}

/** `alt('↑')` is `⌥↑` or `Alt+↑`. */
export const alt = (key: string, mac = isMac) => (mac ? `⌥${key}` : `Alt+${key}`);
