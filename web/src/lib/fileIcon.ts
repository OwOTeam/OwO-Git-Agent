/** Icons by file ending. The names are those of the package material-icon-theme. */
const ENDINGS: Record<string, string> = {
  rust: 'rs', go: 'go', typescript: 'ts mts cts', javascript: 'js mjs cjs', react_ts: 'tsx', react: 'jsx',
  python: 'py pyi pyw', jupyter: 'ipynb', java: 'java', kotlin: 'kt kts', swift: 'swift', c: 'c', h: 'h',
  cpp: 'cpp cc cxx', hpp: 'hpp hh hxx', csharp: 'cs', fsharp: 'fs fsx', visualstudio: 'sln slnx vb', php: 'php', ruby: 'rb',
  dart: 'dart', lua: 'lua', html: 'html htm', css: 'css', sass: 'scss sass', less: 'less', vue: 'vue',
  svelte: 'svelte', astro: 'astro', json: 'json jsonc json5', yaml: 'yml yaml', toml: 'toml', xml: 'xml xaml',
  markdown: 'md mdx', database: 'sql db sqlite', console: 'sh bash zsh fish', powershell: 'ps1 psm1', cmake: 'cmake',
  gradle: 'gradle', perl: 'pl pm', r: 'r', julia: 'jl', scala: 'scala', haskell: 'hs', elixir: 'ex exs',
  erlang: 'erl', clojure: 'clj cljs', zig: 'zig', nim: 'nim', ocaml: 'ml mli', assembly: 'asm s', solidity: 'sol',
  graphql: 'graphql gql', proto: 'proto', terraform: 'tf tfvars', nix: 'nix', tex: 'tex', shader: 'glsl wgsl hlsl',
  groovy: 'groovy', crystal: 'cr', prisma: 'prisma', settings: 'ini cfg conf env properties', 'objective-c': 'm',
  'objective-cpp': 'mm', cuda: 'cu', vim: 'vim', webassembly: 'wasm wat', image: 'png jpg jpeg gif webp ico avif',
  svg: 'svg', font: 'woff woff2 ttf otf', pdf: 'pdf', zip: 'zip gz tar 7z xz tgz bz2 tbz2 txz zst tzst jar war apk whl nupkg vsix', video: 'mp4 m4v webm ogv mov mkv avi wmv mpg mpeg',
  audio: 'mp3 wav ogg oga opus flac m4a aac weba wma aif aiff mid midi', table: 'csv tsv xlsx xlsm xls', log: 'log', diff: 'diff patch', certificate: 'pem crt cer',
  document: 'txt', word: 'docx docm doc', powerpoint: 'pptx pptm ppt', drawio: 'drawio dio', lock: 'lock',
};

const NAMES = new Map(Object.entries({
  dockerfile: 'docker', 'docker-compose.yml': 'docker', 'compose.yml': 'docker', 'compose.yaml': 'docker',
  makefile: 'makefile', 'cmakelists.txt': 'cmake', 'cargo.toml': 'rust', 'cargo.lock': 'rust', 'go.mod': 'go',
  'go.sum': 'go', 'package.json': 'nodejs', 'package-lock.json': 'nodejs', '.gitignore': 'git',
  '.gitattributes': 'git', '.gitmodules': 'git', license: 'license', 'license.txt': 'license', 'license.md': 'license',
  'readme.md': 'readme', 'tsconfig.json': 'tsconfig', '.env': 'settings', '.editorconfig': 'settings',
  'vite.config.ts': 'vite', gemfile: 'ruby', jenkinsfile: 'groovy',
}));

const BY_ENDING = new Map(
  Object.entries(ENDINGS).flatMap(([icon, endings]) => endings.split(' ').map((ending) => [ending, icon] as const)),
);

/** Folders that have an icon of their own, open and closed. */
const FOLDERS = new Map(
  Object.entries({
    src: 'src source', docs: 'doc docs documentation wiki', test: 'test tests spec specs e2e __tests__', github: '.github',
    scripts: 'script scripts bin', images: 'images img pictures', public: 'public static', components: 'components',
    lib: 'lib libs', config: 'config configs .config', api: 'api', dist: 'dist build out',
  }).flatMap(([icon, names]) => names.split(' ').map((name) => [name, icon] as const)),
);

export function folderIcon(name: string, open: boolean): string {
  // `src/main/java` is drawn as one row; its beginning says what it is.
  const icon = FOLDERS.get(name.split('/')[0]!.toLowerCase());
  return `folder${icon ? `-${icon}` : ''}${open ? '-open' : ''}`;
}

export const FOLDER_ICONS = [undefined, ...new Set(FOLDERS.values())].flatMap((icon) =>
  ['', '-open'].map((end) => `folder${icon ? `-${icon}` : ''}${end}`),
);

export const ICONS = [...new Set([...Object.keys(ENDINGS), ...NAMES.values(), 'file'])];

/** Name of the icon for a path. Unknown files get a plain sheet. */
export function fileIcon(path: string): string {
  const name = path.slice(path.lastIndexOf('/') + 1).toLowerCase();
  const ending = name.slice(name.lastIndexOf('.') + 1);
  return NAMES.get(name) ?? (name.startsWith('dockerfile.') ? 'docker' : undefined) ?? BY_ENDING.get(ending) ?? 'file';
}
