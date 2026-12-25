const START = 'claude-';
/** `claude-opus-4-5-20251101`, and `claude-opus-5-6[1m]` for a larger context. */
const END = /(-\d{8}|\[[^\]]*\]|-latest)+$/;

/**
 * `claude-opus-5-6` as people say it: `Opus 5.6`. The names of other makers are
 * what people say already.
 */
export function modelName(id: string): string {
  if (!id.startsWith(START)) return id;
  const parts = id.slice(START.length).replace(END, '').split('-').filter(Boolean);
  const words = parts.filter((part) => !/^\d+$/.test(part)).map((word) => word.charAt(0).toUpperCase() + word.slice(1));
  // Older ones have the number first, as in `claude-3-5-sonnet`.
  const version = parts.filter((part) => /^\d+$/.test(part)).join('.');
  return words.length ? [...words, version].filter(Boolean).join(' ') : id;
}
