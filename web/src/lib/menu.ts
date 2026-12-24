import type { LucideIcon } from 'lucide-react';

export interface MenuItem {
  label: string;
  icon?: LucideIcon;
  /** Shown at the end of the row, such as a shortcut. */
  hint?: string;
  danger?: boolean;
  disabled?: boolean;
  run: () => void;
}

/** `null` draws a line. */
export type MenuEntry = MenuItem | null;
