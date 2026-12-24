/** The part of a window that is needed here, so that no window is needed to test it. */
export interface Page {
  loadURL: (address: string) => Promise<void>;
  isDestroyed: () => boolean;
  webContents: { isLoading: () => boolean };
}

const WAITS = [300, 1000, 3000];
const pause = (time: number) => new Promise((done) => setTimeout(done, time));

/**
 * Chromium breaks off whatever is loading when the network changes, even if it
 * comes from this computer. Right after the start of the system, that happens
 * as soon as the Wi-Fi connects.
 */
export async function load(page: Page, address: string, waits: readonly number[] = WAITS): Promise<void> {
  for (let tried = 0; ; tried++) {
    // After a failure, Chromium loads a page of its own. If that ends later, it
    // counts as the end of ours, and this would go on without any pause.
    while (!page.isDestroyed() && page.webContents.isLoading()) await pause(50);
    if (page.isDestroyed()) return;
    try {
      return await page.loadURL(address);
    } catch (error) {
      // The page went on by itself in the meantime, for example to load again.
      if ((error as { code?: unknown }).code === 'ERR_ABORTED') return;
      const wait = waits[tried];
      // Its own message contains the address, and with it the code to sign in.
      if (wait === undefined) throw new Error(String((error as { code?: unknown }).code ?? 'ERR_FAILED'));
      await pause(wait);
    }
  }
}

/** The page brings all other words. Here it is what is missing. */
const WORDS = {
  zh: { title: '界面没有加载出来', text: '服务可能没有运行。你的仓库不受影响。', again: '重新加载', quit: '退出' },
  en: {
    title: 'The interface did not load',
    text: 'Perhaps the service is not running. Your repositories are not affected.',
    again: 'Load again',
    quit: 'Quit',
  },
  de: {
    title: 'Die Oberfläche wurde nicht geladen',
    text: 'Vielleicht läuft der Dienst nicht. Deine Repositorys sind nicht betroffen.',
    again: 'Neu laden',
    quit: 'Beenden',
  },
};

export const wordsFor = (locale: string) => WORDS[locale.slice(0, 2) as keyof typeof WORDS] ?? WORDS.en;
