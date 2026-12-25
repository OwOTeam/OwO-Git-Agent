const isBack = () => new Promise((resolve) => addEventListener('focus', resolve, { once: true }));

/**
 * Only the window in front may write to the clipboard. Whoever clicks "copy"
 * and goes on to another program at once would get an error of the browser. So
 * the text is written as soon as they are back.
 */
export async function toClipboard(text: string): Promise<void> {
  for (;;) {
    const inFront = document.hasFocus();
    try {
      return await navigator.clipboard.writeText(text);
    } catch (error) {
      if (inFront && document.hasFocus()) throw error;
      if (!document.hasFocus()) await isBack();
    }
  }
}
