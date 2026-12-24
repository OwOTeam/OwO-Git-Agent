const ONE = 1e9;

/** As the service does it: a fifth. */
export const remainder = (start: number) => Math.trunc(start / 5);

/** An amount for a field, such as `12.5`. */
export const inUnits = (amount: number, language: string) =>
  new Intl.NumberFormat(language, { maximumFractionDigits: 2, useGrouping: false }).format(amount / ONE);

/** Reads an amount as it was typed. `null` if the field is empty, `undefined` if it is no amount. */
export function readUnits(text: string): number | null | undefined {
  const typed = text.trim().replace(/^[$¥€]\s*|\s*[$¥€]$/g, '');
  if (!typed) return null;
  // A comma is the decimal sign of German.
  if (!/^\d{1,9}([.,]\d{1,9})?$/.test(typed)) return undefined;
  return Math.round(Number(typed.replace(',', '.')) * ONE);
}

/** How full the bar is, in percent. */
/** The colour of a bar, by the whole number it shows: green, yellow from 50 %, red below 20 %. */
export const tier = (percent: number) => (percent > 50 ? 'much' : percent >= 20 ? 'half' : 'little');

export const share = (left: number | null, start: number | null) =>
  left === null || !start ? 0 : Math.min(100, Math.max(0, (left / start) * 100));
