import { ApiError } from '../api/client';

/** Together about two seconds. A change of the network is over sooner. */
const WAITS = [200, 600, 1500];

export const pause = (time: number) => new Promise<void>((done) => setTimeout(done, time));

/**
 * Loads a part of the program that is not there from the beginning. Chrome
 * breaks off whatever is loading when the network changes, for example with
 * every Wi-Fi or VPN, and even if it comes from this computer.
 */
export async function later<Part>(load: () => Promise<Part>, waits: readonly number[] = WAITS): Promise<Part> {
  for (const wait of waits) {
    try {
      return await load();
    } catch {
      await pause(wait);
    }
  }
  return load().catch((error) => {
    throw new ApiError('part_missing', String(error));
  });
}
