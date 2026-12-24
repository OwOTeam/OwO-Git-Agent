import type { LucideIcon } from 'lucide-react';
import { createContext, useContext, type ComponentType, type ReactNode } from 'react';
import type { ApiError } from '../api/client';

export interface ButtonProps {
  icon?: LucideIcon;
  kind?: 'primary' | 'quiet';
  type?: 'button' | 'submit';
  busy?: boolean;
  disabled?: boolean;
  /** For a button whose words need the row around them. */
  label?: string;
  onClick?: () => void;
  children: ReactNode;
}

export type Tone = 'good' | 'active' | 'plain' | 'warning' | 'problem';

/**
 * What both interfaces build in their own way. Larger parts, such as the
 * signing settings, are written once with these and look at home in each.
 */
export interface Kit {
  Button: ComponentType<ButtonProps>;
  Field: ComponentType<{ label: string; hint?: ReactNode; children: ReactNode }>;
  /** A name on the left and a control on the right. */
  Choice: ComponentType<{ label: string; hint?: ReactNode; children: ReactNode }>;
  Card: ComponentType<{ title?: string; children: ReactNode }>;
  Tag: ComponentType<{ tone?: Tone; icon?: LucideIcon; title?: string; children: ReactNode }>;
  /** Something the user should know before going on. */
  Note: ComponentType<{ children: ReactNode }>;
  Disclose: ComponentType<{ summary: string; onOpen?: () => void; children: ReactNode }>;
  Loading: ComponentType<{ label?: string }>;
  Problem: ComponentType<{ error: ApiError; onRetry?: () => void }>;
  Views: ComponentType<{
    label: string;
    value: string;
    options: { id: string; label: string }[];
    onChange: (id: string) => void;
  }>;
  /** Class names. */
  names: { input: string; check: string; muted: string; mono: string; raw: string; row: string; stack: string };
}

const Context = createContext<Kit | null>(null);

export const KitProvider = Context;

export function useKit(): Kit {
  const kit = useContext(Context);
  if (!kit) throw new Error('KitProvider is missing');
  return kit;
}
