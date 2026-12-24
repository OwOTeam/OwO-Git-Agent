import { fileIcon } from '../lib/fileIcon';

/** Part of the program, so the icons are there without a connection. */
const FILES = import.meta.glob<string>(
  '/node_modules/material-icon-theme/icons/{rust,go,typescript,javascript,react_ts,react,python,jupyter,java,kotlin,swift,c,h,cpp,hpp,csharp,fsharp,visualstudio,php,ruby,dart,lua,html,css,sass,less,vue,svelte,astro,json,yaml,toml,xml,markdown,database,console,powershell,cmake,gradle,perl,r,julia,scala,haskell,elixir,erlang,clojure,zig,nim,ocaml,assembly,solidity,graphql,proto,terraform,nix,tex,shader,groovy,crystal,prisma,settings,objective-c,objective-cpp,cuda,vim,webassembly,image,svg,font,pdf,zip,video,audio,table,log,diff,certificate,document,word,powerpoint,drawio,lock,docker,makefile,nodejs,git,license,readme,tsconfig,vite,file}.svg',
  { eager: true, query: '?url&no-inline', import: 'default' },
);

export const iconAddress = (icon: string) => FILES[`/node_modules/material-icon-theme/icons/${icon}.svg`];

/** The logo of the language. The name of the file says the same in words. */
export function FileIcon({ path, size = 16 }: { path: string; size?: number }) {
  return <img className="file-icon" src={iconAddress(fileIcon(path))} alt="" width={size} height={size} />;
}
