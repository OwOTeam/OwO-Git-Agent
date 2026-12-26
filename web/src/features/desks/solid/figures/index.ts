import { boxed } from './boxed';
import { bubble } from './bubble';
import type { Build } from './figure';
import { round } from './round';

/** Whoever is not in here has a round head. */
const KINDS: Record<string, Build> = { claude: bubble, codex: boxed };

export const figureFor = (agent: string): Build => KINDS[agent] ?? round;
