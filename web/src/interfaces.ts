import type { InterfaceId } from './api/types';
import type { InterfaceParts } from './logic/Root';

/**
 * The interfaces that can be chosen. Each has its own folder and is loaded
 * only when it is used, so their styles never meet. Another one means another
 * folder and another line here.
 */
export const INTERFACES: Record<InterfaceId, () => Promise<{ default: InterfaceParts }>> = {
  glass: () => import('./glass'),
  classic: () => import('./classic'),
};

const KEY = 'owo-interface';

/** The last one that was used, for when the service cannot be asked. */
export function lastInterface(): InterfaceId {
  return localStorage.getItem(KEY) === 'classic' ? 'classic' : 'glass';
}

export function rememberInterface(id: InterfaceId) {
  localStorage.setItem(KEY, id);
}
