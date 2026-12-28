import type { Agent, ModelChoice, TaskPermission } from './types';

export type TaskRoute = ModelChoice;
export type TaskPayer = 'metered' | 'local' | 'unknown';
export interface ModelContext {
  tokens: number;
  known: boolean;
}

export interface ToolTrial {
  result: 'yes' | 'no' | 'unavailable' | 'unsupported';
  reason?: string;
  warnings: 'small_context'[];
  context: ModelContext;
}

interface Availability {
  available: boolean;
  reason: string | null;
  payer: TaskPayer;
}

export interface TaskModel extends Availability {
  model: string;
  context: ModelContext;
  trial: ToolTrial | null;
}

export interface TaskLevel {
  permission: TaskPermission;
  meaning: 'plan' | 'ask' | 'edit_in_folder' | 'full';
  available: boolean;
}

export interface TaskSource extends Availability {
  id: string;
  name: string;
  agent: Agent;
  local: boolean;
  this_computer: boolean;
  permissions: TaskLevel[];
  models: TaskModel[];
  list_error: string | null;
}

export interface TaskModels {
  revision: number;
  sources: TaskSource[];
  last: TaskRoute | null;
}

export interface TaskPreview {
  route: TaskRoute;
  agent: Agent;
  name: string;
  permission: TaskPermission;
  payer: TaskPayer;
  trial: ToolTrial | null;
  will_try: boolean;
  warnings: ('small_context' | 'tries_tools')[];
  context: ModelContext;
  seen_route: string;
}

export interface RoutedTask {
  starting?: boolean;
  bill?: { requests: number; cost: number | null; incomplete: boolean };
  route?: TaskRoute | null;
  provider_name?: string | null;
  payer?: TaskPayer | null;
  result?: 'nothing_done' | null;
}
