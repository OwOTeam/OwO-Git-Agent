import { createContext, useContext, useMemo, useState, type ReactNode } from 'react';
import type { Missed } from '../api/follow';
import type { Before, Screening } from '../api/secrets';
import type { Submodule } from '../api/submodules';
import type { TreeStart } from '../api/trees';
import type { CardSource, Project } from '../api/types';
import type { StarProblem } from './star';

/** A window for something that is not needed all the time. */
export type Tool =
  | { kind: 'compare'; project: Project; from: string; to: string }
  | { kind: 'file'; project: Project; path: string; commit?: string; view: 'history' | 'lines' }
  | { kind: 'tidy'; project: Project }
  | { kind: 'remotes'; project: Project }
  | { kind: 'steps'; project: Project }
  /** What takes up space on the disk. */
  | { kind: 'storage'; project: Project }
  /** Which packages of other people it uses. */
  | { kind: 'packages'; project: Project }
  /** All folders of the repository. */
  | { kind: 'trees'; project: Project }
  /** Makes another one. `first` is what was chosen before. */
  | { kind: 'new_tree'; project: Project; first?: TreeStart }
  /** The other repositories inside of this one. */
  | { kind: 'submodules'; project: Project }
  /** Brings them to the noted commits. `paths` is null for all that are elsewhere, `back` leads to the list afterwards. */
  | { kind: 'update_submodules'; project: Project; paths: string[] | null; back?: boolean }
  /** Downloads another repository into this one. `back` leads to the list afterwards. */
  | { kind: 'new_submodule'; project: Project; back?: boolean }
  /** Another address for one of them, or the newest commits on its server. */
  | { kind: 'submodule_address' | 'newest_submodule'; project: Project; one: Submodule }
  /** The rules for ignored files. */
  | { kind: 'ignore'; project: Project }
  /** Adds a rule for a new file. */
  | { kind: 'ignore_file'; project: Project; path: string }
  /** Why a file or folder is ignored. */
  | { kind: 'ignored'; project: Project; path: string }
  /** Secrets in what is already committed. */
  | { kind: 'leaks'; project: Project }
  /** What looks like a secret, before a commit or a push. `answer` gets what the user accepts. */
  | { kind: 'secrets'; project: Project; before: Before; first: Screening; answer: (accepted: string[] | null) => void }
  /** With `toWords`, it opens at the words the source quotes, and not at the end. */
  | { kind: 'talk'; project: Project; source: CardSource; toWords?: boolean; ofHelper?: boolean }
  /** Which model answers questions about it. */
  | { kind: 'model'; project: Project }
  /** Whether its agents should get the skill that comes with the program. */
  | { kind: 'pack'; project: Project }
  /** Whether conversations may be read. For all projects, so it names none. */
  | { kind: 'consent' }
  /** The line of heavy work, of all projects and of programs in a terminal. */
  | { kind: 'queue' }
  /** Which agents outside of the program use it. For all projects. */
  | { kind: 'visits'; asks?: boolean }
  /** What they have changed with Git without a question, although the user wants one. */
  | { kind: 'missed'; all: Missed[] }
  /** Asks for a star for this program. `byItself` if nobody has clicked for it. */
  | { kind: 'star'; problem: StarProblem | null; byItself: boolean }
  /** One of them wants a Git command, and somebody has to decide. */
  | { kind: 'request'; id: string };

interface Tools {
  tool: Tool | null;
  open: (tool: Tool) => void;
  close: () => void;
  /** Projects whose terminal is visible. */
  terminals: ReadonlySet<string>;
  showTerminal: (project: { id: string }, visible: boolean) => void;
}

const Context = createContext<Tools | null>(null);

export function useTools(): Tools {
  const value = useContext(Context);
  if (!value) throw new Error('ToolsProvider is missing');
  return value;
}

export function ToolsProvider({ children }: { children: ReactNode }) {
  const [tool, open] = useState<Tool | null>(null);
  const [terminals, setTerminals] = useState<ReadonlySet<string>>(new Set());
  const value = useMemo<Tools>(
    () => ({
      tool,
      open,
      close: () => open(null),
      terminals,
      showTerminal: (project, visible) => {
        const next = new Set(terminals);
        if (visible) next.add(project.id);
        else next.delete(project.id);
        setTerminals(next);
      },
    }),
    [tool, terminals],
  );
  return <Context value={value}>{children}</Context>;
}
