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
