import type { LucideIcon } from 'lucide-react';

export interface MenuItem {
  label: string;
  icon?: LucideIcon;
  /** Shown at the end of the row, such as a shortcut. */
  hint?: string;
  danger?: boolean;
  disabled?: boolean;
  disabledReason?: string;
  run: () => void;
}

/** Several values of the same thing, side by side in one row. */
export interface MenuChoice {
  label: string;
  icon?: LucideIcon;
  choices: { id: string; label: string; text: string; on: boolean; run: () => void }[];
}

/** `null` draws a line. */
export type MenuEntry = MenuItem | MenuChoice | null;
