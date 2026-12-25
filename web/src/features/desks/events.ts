import { CircleX, CornerDownLeft, GitMerge, Hand, Mail, MessageSquare, Unlink, type LucideIcon } from 'lucide-react';
import type { DeskEventKind } from '../../api/desks';

export const EVENT_ICONS: Record<DeskEventKind, LucideIcon> = {
  handed_out: Mail,
  told: MessageSquare,
  returned: CornerDownLeft,
  asked: Hand,
  broke: CircleX,
  merged: GitMerge,
  cut_off: Unlink,
};
