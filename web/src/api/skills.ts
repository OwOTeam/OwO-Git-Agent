/** Skills of AI agents. */

export interface SkillAgent {
  id: string;
  name: string;
  installed: boolean;
  user_switch: boolean;
  project_switch: boolean;
}

export interface SkillInfo {
  name: string;
  description: string;
  when_to_use: string | null;
  author: string | null;
  version: string | null;
  license: string | null;
  compatibility: string | null;
  trigger: 'automatic' | 'paths' | 'user' | 'agent';
  paths: string[];
  argument_hint: string | null;
  allowed_tools: string[];
}

export interface Skill extends SkillInfo {
  id: string;
  agent: string;
  place: 'user' | 'project' | 'system';
  folder: string;
  path: string;
  origin: string;
  source: string | null;
  state: {
    enabled: boolean;
    mode: string | null;
    decided_by: 'user' | 'project' | null;
    user_switch: boolean;
    project_switch: boolean;
  };
}

export interface SkillList {
  agents: SkillAgent[];
  skills: Skill[];
  problems: { path: string; error: string }[];
}

export interface MarketSkill {
  id: string;
  name: string;
  author: string;
  source: string;
  installs: number;
}

export interface MarketSkillDetail extends SkillInfo {
  id: string;
  source: string;
  text: string;
  files: string[];
  audits: { scanner: string; passed: boolean; risk: string | null; summary: string }[];
  hash: string;
}

/** `older` was written by an older version of the program, and nobody has changed it since. */
export type PackState = 'missing' | 'current' | 'older' | 'newer' | 'edited';

/** A folder that one or more agents on this computer read. */
export interface PackPlace {
  folder: string;
  agents: string[];
  state: PackState;
  /** Leads to the one copy of the program. Otherwise it is a copy of its own. */
  linked: boolean;
  version: string | null;
}

/** The skill that comes with the program. */
export interface Pack {
  name: string;
  version: string;
  description: string;
  files: { path: string; text: string }[];
  user: PackPlace[];
  /** Empty without a project. */
  project: PackPlace[];
}

export interface PackCheck {
  /** Nobody has decided yet about this project. */
  ask: boolean;
  updated: boolean;
  version: string;
}
