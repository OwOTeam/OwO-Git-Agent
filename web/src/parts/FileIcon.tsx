import { fileIcon, folderIcon } from '../lib/fileIcon';

/** Part of the program, so the icons are there without a connection. */
const FILES = import.meta.glob<string>(
  '/node_modules/material-icon-theme/icons/{rust,go,typescript,javascript,react_ts,react,python,jupyter,java,kotlin,swift,c,h,cpp,hpp,csharp,fsharp,visualstudio,php,ruby,dart,lua,html,css,sass,less,vue,svelte,astro,json,yaml,toml,xml,markdown,database,console,powershell,cmake,gradle,perl,r,julia,scala,haskell,elixir,erlang,clojure,zig,nim,ocaml,assembly,solidity,graphql,proto,terraform,nix,tex,shader,groovy,crystal,prisma,settings,objective-c,objective-cpp,cuda,vim,webassembly,image,svg,font,pdf,zip,video,audio,table,log,diff,certificate,document,word,powerpoint,drawio,lock,docker,makefile,nodejs,git,license,readme,tsconfig,vite,file,folder,folder-open,folder-src,folder-src-open,folder-docs,folder-docs-open,folder-test,folder-test-open,folder-github,folder-github-open,folder-scripts,folder-scripts-open,folder-images,folder-images-open,folder-public,folder-public-open,folder-components,folder-components-open,folder-lib,folder-lib-open,folder-config,folder-config-open,folder-api,folder-api-open,folder-dist,folder-dist-open}.svg',
  { eager: true, query: '?url&no-inline', import: 'default' },
);

export const iconAddress = (icon: string) => FILES[`/node_modules/material-icon-theme/icons/${icon}.svg`];

/** The logo of the language. The name of the file says the same in words. */
export function FileIcon({ path, size = 16 }: { path: string; size?: number }) {
  return <img className="file-icon" src={iconAddress(fileIcon(path))} alt="" width={size} height={size} />;
}

export function FolderIcon({ name, open, size = 16 }: { name: string; open: boolean; size?: number }) {
  return <img className="file-icon" src={iconAddress(folderIcon(name, open))} alt="" width={size} height={size} />;
}
