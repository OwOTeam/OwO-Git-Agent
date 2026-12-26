/** Which packages of other people a project uses, as its own files say it. */
export interface PackagesView {
  groups: PackageGroup[];
  /** Files of package managers that the program cannot read yet. */
  others: { name: string; files: string[]; count: number }[];
  /** Lists that ask for nothing. */
  bare: number;
  /** There are more lists than are read. */
  cut: boolean;
  /** Places that are not in `groups`, because there are too many. */
  left_out: number;
}

export type PackageKind = 'npm' | 'pnpm' | 'yarn' | 'cargo' | 'go' | 'dart';

/** One lock file with all lists that belong to it, or a list alone. */
export interface PackageGroup {
  kind: PackageKind;
  /** Relative to the project, and empty for the project itself. */
  folder: string;
  files: string[];
  direct: number;
  brought: number;
  /** Parts of the project itself. They are not in the list. */
  own: number;
  /** The ones the project asks for come first. */
  packages: Package[];
  /** Counted, but too many for the list. */
  left_out: number;
  troubles: PackageTrouble[];
}

export interface PackageTrouble {
  path: string;
  /** Name of an error. */
  code: string;
  /** The line, what wrote the file, the file that was used instead, or the package manager without one. */
  detail: string;
}

/** `null` always means that the files do not say it. */
export interface Package {
  name: string;
  version: string | null;
  licence: string | null;
  /** The project asks for it itself. */
  direct: boolean;
  /** The lock file does not have what the project asks for, so this is only the most likely entry. */
  probable: boolean;
  /** The project says which version is taken, whoever needs the package. */
  pinned: boolean;
  only_dev: boolean | null;
  /** Runs a program of its own while it is installed. */
  script: boolean | null;
  /** What the project asks for, such as `^1.2`. */
  asked: string[];
  /** What the project calls it, if that is another name. */
  aliases: string[];
  /** `sdk` comes with Dart or Flutter itself, and has no version of its own. */
  origin: 'registry' | 'git' | 'file' | 'sdk' | null;
  /** Everywhere, if both are empty. */
  systems: { only: string[]; except: string[] };
}
