/** What goes away together with the folder of a submodule. */
export interface Loss {
  path: string;
  /** Never pushed, as far as this computer knows. */
  commits: number;
  /** With changes, and new ones. */
  files: number;
  /** Made by this program, with something that no server has. */
  backups: number;
  /** The first names. */
  ignored: string[];
  more_ignored: boolean;
  /** What was seen. Sent back when somebody agrees to lose it. */
  state: string;
}
