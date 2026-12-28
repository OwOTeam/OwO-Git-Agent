import type { GitRequest, ReadDecision, ReadRequest, Requests } from '../api/requests';

/** Only the list and the waiting clock are shared. A read has no Git operation or preview. */
export type Pending = GitRequest | (ReadRequest & { working: false; round: 1 });

export const pending = ({ reads, requests }: Requests): Pending[] => [
  ...reads.map((read) => ({ ...read, working: false, round: 1 }) as const),
  ...requests,
];

export const keyOf = ({ id, round }: Pending) => `${id}:${round}`;

/** A request that could be billed by usage needs its own decision every time. */
export function mayDecideRead(request: ReadRequest, decision: ReadDecision) {
  if (decision === 'no') return true;
  if (!request.talk) return !request.ask && (decision === 'allow' || decision === 'local_only');
  if (decision === 'once') return true;
  return decision === 'project' && request.lasting === true && (!request.ask || request.ask.payer === 'subscription');
}

/** What still waits for the user. Commands of Git can come from a further folder of the project. */
export function waitingIn(requests: Pending[], project: string, folders: string[] = []) {
  return requests.filter(
    (request) => !request.working && (request.project === project || ('operation' in request && folders.includes(request.project))),
  );
}
