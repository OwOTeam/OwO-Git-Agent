import type { InterfaceId, Language } from './types';

export type FeedbackKind = 'bug' | 'feature' | 'docs' | 'other';
export type FeedbackImpact = 'data_loss' | 'blocked' | 'minor';
export type FeedbackField =
  | 'happened' | 'reproduce' | 'expected'
  | 'wanted' | 'example' | 'workaround'
  | 'location' | 'problem' | 'suggestion'
  | 'content';

export interface FeedbackDraft {
  kind: FeedbackKind;
  title: string;
  fields: Partial<Record<FeedbackField, string>>;
  impact?: FeedbackImpact;
  environment?: { version: string; build: string; interface: InterfaceId; language: Language };
}

export interface FeedbackPlatform {
  system: string;
  arch: string;
}

export interface FeedbackPreview {
  title: string;
  body: string;
}

export interface FeedbackRequest {
  draft: FeedbackDraft;
  login: string;
}

export interface FeedbackResult {
  url: string;
}
