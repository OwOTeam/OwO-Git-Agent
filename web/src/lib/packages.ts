import type { Package, PackageGroup, PackageKind, PackagesView } from '../api/packages';

/** The names of the package managers are the same in every language. */
export const MANAGERS: Record<PackageKind, string> = {
  npm: 'npm',
  pnpm: 'pnpm',
  yarn: 'Yarn',
  cargo: 'Cargo',
  go: 'Go',
  dart: 'Dart',
};

/** What the files of a package manager never say, as a text for below the list. */
export const LIMITS: Record<PackageKind, string | null> = {
  npm: null,
  pnpm: 'packages.lock_text',
  yarn: 'packages.lock_text',
  cargo: 'packages.cargo_text',
  go: 'packages.go_text',
  dart: 'packages.dart_text',
};

const SYSTEMS: Record<string, string> = {
  windows: 'Windows',
  macos: 'macOS',
  linux: 'Linux',
  android: 'Android',
  ios: 'iOS',
  freebsd: 'FreeBSD',
  openbsd: 'OpenBSD',
  netbsd: 'NetBSD',
  aix: 'AIX',
  sunos: 'SunOS',
};

export const systemNames = (systems: string[]) => systems.map((name) => SYSTEMS[name] ?? name).join(', ');

/** They say which file was taken, but the list is complete all the same. */
const HARMLESS = ['packages_lock_unused', 'packages_lock_beside', 'packages_lock_missing'];

/** All groups added up, and whether something is missing in the sum. */
export function addUp({ groups, others, cut, left_out }: PackagesView) {
  const add = (count: (group: PackageGroup) => number) => groups.reduce((sum, group) => sum + count(group), 0);
  return {
    direct: add((group) => group.direct),
    brought: add((group) => group.brought),
    partly:
      cut ||
      left_out > 0 ||
      others.length > 0 ||
      groups.some((group) => group.troubles.some(({ code }) => !HARMLESS.includes(code))),
  };
}

/** One group with only the packages that have all of the words in their name. */
export interface Hits {
  group: PackageGroup;
  direct: Package[];
  brought: Package[];
}

/** While somebody searches, groups without a hit are left out. */
export function search(groups: PackageGroup[], text: string): Hits[] {
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  const fits = ({ name, aliases }: Package) => {
    const names = [name, ...aliases].join(' ').toLowerCase();
    return words.every((word) => names.includes(word));
  };
  const all = groups.map((group) => {
    const found = words.length ? group.packages.filter(fits) : group.packages;
    return {
      group,
      direct: found.filter((one) => one.direct),
      brought: found.filter((one) => !one.direct),
    };
  });
  return words.length ? all.filter((hits) => hits.direct.length + hits.brought.length > 0) : all;
}

/** Then it is said once for all of them, and not in every line. */
export const noLicences = ({ packages }: PackageGroup) => packages.every((one) => one.licence === null);

/** How many lines there are after the next click on "more". */
export const nextStep = (shown: number, all: number, step: number) => Math.min(all, shown + step);

/** One sentence after the other. Chinese has no space between them. */
export const sentences = (...all: (string | false)[]) =>
  all.filter(Boolean).reduce<string>((text, next) => (text && !text.endsWith('。') ? `${text} ${next}` : `${text}${next}`), '');
