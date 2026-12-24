/** What a file can be shown as, besides its text. */
export type Format = 'markdown' | 'diagram' | 'svg' | 'image' | 'audio' | 'video' | 'pdf' | 'word' | 'slides' | 'sheets' | 'archive';

/** Many programs give their ZIP files a name of their own. */
const ARCHIVES =
  'zip 7z tar gz tgz bz2 tbz2 xz txz zst tzst jar war ear aar apk ipa whl nupkg vsix xpi crx epub cbz crate gem';

const TYPES: Record<string, [Format, string]> = {
  ...Object.fromEntries(ARCHIVES.split(' ').map((ending) => [ending, ['archive', 'application/octet-stream']])),
  md: ['markdown', 'text/plain'],
  markdown: ['markdown', 'text/plain'],
  mdx: ['markdown', 'text/plain'],
  drawio: ['diagram', 'text/plain'],
  dio: ['diagram', 'text/plain'],
  'drawio.xml': ['diagram', 'text/plain'],
  'drawio.svg': ['diagram', 'image/svg+xml'],
  'drawio.png': ['diagram', 'image/png'],
  svg: ['svg', 'image/svg+xml'],
  png: ['image', 'image/png'],
  apng: ['image', 'image/apng'],
  jpg: ['image', 'image/jpeg'],
  jpeg: ['image', 'image/jpeg'],
  gif: ['image', 'image/gif'],
  webp: ['image', 'image/webp'],
  avif: ['image', 'image/avif'],
  bmp: ['image', 'image/bmp'],
  ico: ['image', 'image/x-icon'],
  mp3: ['audio', 'audio/mpeg'],
  wav: ['audio', 'audio/wav'],
  ogg: ['audio', 'audio/ogg'],
  oga: ['audio', 'audio/ogg'],
  opus: ['audio', 'audio/ogg'],
  flac: ['audio', 'audio/flac'],
  m4a: ['audio', 'audio/mp4'],
  aac: ['audio', 'audio/aac'],
  weba: ['audio', 'audio/webm'],
  mp4: ['video', 'video/mp4'],
  m4v: ['video', 'video/mp4'],
  webm: ['video', 'video/webm'],
  ogv: ['video', 'video/ogg'],
  mov: ['video', 'video/mp4'],
  mkv: ['video', 'video/x-matroska'],
  // No browser plays these. They are here so that the player of the system is offered.
  avi: ['video', 'video/x-msvideo'],
  wmv: ['video', 'video/x-ms-wmv'],
  mpg: ['video', 'video/mpeg'],
  mpeg: ['video', 'video/mpeg'],
  wma: ['audio', 'audio/x-ms-wma'],
  aif: ['audio', 'audio/aiff'],
  aiff: ['audio', 'audio/aiff'],
  mid: ['audio', 'audio/midi'],
  midi: ['audio', 'audio/midi'],
  pdf: ['pdf', 'application/pdf'],
  docx: ['word', 'application/octet-stream'],
  docm: ['word', 'application/octet-stream'],
  dotx: ['word', 'application/octet-stream'],
  pptx: ['slides', 'application/octet-stream'],
  pptm: ['slides', 'application/octet-stream'],
  potx: ['slides', 'application/octet-stream'],
  ppsx: ['slides', 'application/octet-stream'],
  xlsx: ['sheets', 'application/octet-stream'],
  xlsm: ['sheets', 'application/octet-stream'],
  xltx: ['sheets', 'application/octet-stream'],
};

function typeOf(path: string): [Format, string] | null {
  const name = path.slice(path.lastIndexOf('/') + 1).toLowerCase();
  const endings = name.split('.').slice(1);
  // `plan.drawio.svg` is a diagram first and a picture second.
  return TYPES[endings.slice(-2).join('.')] ?? TYPES[endings.at(-1) ?? ''] ?? null;
}

export const formatOf = (path: string): Format | null => typeOf(path)?.[0] ?? null;

/** Decided here and never by the content: a page must not run as a page. */
export const mimeOf = (path: string): string => typeOf(path)?.[1] ?? 'application/octet-stream';

/** Whether the lines of the file are worth reading too. */
export const hasSource = (path: string) => {
  const format = formatOf(path);
  return format === 'markdown' || format === 'svg' || (format === 'diagram' && mimeOf(path) !== 'image/png');
};
