import type { GitRequest, ReadRequest, Requests } from '../api/requests';

/** Only the list and the waiting clock are shared. A read has no Git operation or preview. */
export type Pending = GitRequest | (ReadRequest & { working: false; round: 1 });

export const pending = ({ reads, requests }: Requests): Pending[] => [
  ...reads.map((read) => ({ ...read, working: false, round: 1 }) as const),
  ...requests,
];

export const keyOf = ({ id, round }: Pending) => `${id}:${round}`;

export function readingIn(requests: Pending[], project: string) {
  return requests.filter((request) => 'agents' in request).filter((request) => request.project === project);
}
