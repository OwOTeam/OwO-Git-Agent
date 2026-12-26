import type { ComponentType } from 'react';
import type { ChapterId } from '../../../logic/chapters';
import type { SceneProps } from './parts';
import { AiScene } from './scenes/Ai';
import { BoardScene } from './scenes/Board';
import { BranchesScene } from './scenes/Branches';
import { CommitScene } from './scenes/Commit';
import { ConflictsScene } from './scenes/Conflicts';
import { DesksScene } from './scenes/Desks';
import { MergeScene } from './scenes/Merge';
import { ProjectsScene } from './scenes/Projects';
import { SyncScene } from './scenes/Sync';
import { TasksScene } from './scenes/Tasks';
import { UndoScene } from './scenes/Undo';

/** Every chapter has one, or this does not compile. */
export const SCENES: Record<ChapterId, ComponentType<SceneProps>> = {
  projects: ProjectsScene,
  commit: CommitScene,
  branches: BranchesScene,
  sync: SyncScene,
  merge: MergeScene,
  conflicts: ConflictsScene,
  undo: UndoScene,
  board: BoardScene,
  desks: DesksScene,
  ai: AiScene,
  tasks: TasksScene,
};
