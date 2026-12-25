import type { CardSource, TalkPage } from '../api/types';

/** Only what is said: a quote has no Markdown, and the conversation does. */
const squeezed = (text: string) => text.replace(/[^\p{L}\p{N}]/gu, '').toLowerCase();

/** Enough to be sure. The end of a quote may be shortened. */
const ENOUGH = 40;

/** Whether the loaded part reaches back to the time of a quote. */
export function reaches({ messages, first }: Pick<TalkPage, 'messages' | 'first'>, at: string): boolean {
  const earliest = messages[0]?.at;
  return first === 0 || (earliest ? earliest <= at : false);
}

/**
 * The message with the words a card is based on. The same words can come again
 * as a quote, so the first one after its time counts.
 */
export function spotOf(messages: TalkPage['messages'], { at, quote }: Pick<CardSource, 'at' | 'quote'>): number {
  const since = messages.findIndex((message) => message.at >= at);
  if (since < 0) return -1;
  // The heading of a list stands in the lines above.
  const lines = quote.split('\n').map(squeezed).filter(Boolean);
  const words = lines.at(-1)?.slice(0, ENOUGH);
  if (!words) return since;
  const found = messages.findIndex((message, index) => index >= since && squeezed(message.text).includes(words));
  return found < 0 ? since : found;
}
