/** Places that keep what was typed only for as long as the page is open. */
const places: (() => boolean)[] = [];

export const keepsText = (hasText: () => boolean) => void places.push(hasText);

/** Whether loading the page again would lose something that was typed. Fields
 * that save it by themselves are marked with `data-kept`. */
export function hasUnsavedText(): boolean {
  const fields = [...document.querySelectorAll<HTMLTextAreaElement>('textarea:not([data-kept])')];
  return places.some((hasText) => hasText()) || fields.some((field) => field.value.trim() !== '');
}
