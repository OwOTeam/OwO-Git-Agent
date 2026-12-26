// How large the figures are. The names and the camera have to know it, too.

export interface Build {
  /** How high it sits, above the floor. */
  sits: number;
  /** The middle of the face and the end of the head, above where it stands. */
  face: number;
  top: number;
  /** From the middle of the face to its side. */
  half: number;
}

const BUILDS: Record<string, Build> = {
  claude: { sits: 0.46, face: 1.53, top: 2.05, half: 0.8 },
  codex: { sits: 0.8, face: 1.36, top: 1.86, half: 0.58 },
};

/** Programs that are new here have a round head. */
export const buildOf = (agent: string): Build => BUILDS[agent] ?? { sits: 0.46, face: 1.27, top: 1.84, half: 0.58 };
