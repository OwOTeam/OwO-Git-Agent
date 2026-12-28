import { TriangleAlert, X, type LucideIcon } from 'lucide-react';
import { createContext, useContext, useMemo, type ComponentType, type MouseEvent, type ReactNode } from 'react';
import type { ApiError } from '../api/client';
import type { ChangeKind, FileChange, FileDiff } from '../api/types';
import type { MenuEntry } from '../lib/menu';
import { CloseButton } from './CloseButton';

export interface ButtonProps {
  icon?: LucideIcon;
  /** `remove` for what deletes, `caution` for what throws away the result of a run or costs time again. */
  kind?: 'primary' | 'quiet' | 'remove' | 'caution';
  type?: 'button' | 'submit';
  busy?: boolean;
  disabled?: boolean;
  disabledReason?: string;
  /** Where the focus is when a window opens. */
  first?: boolean;
  /** For a button whose words need the row around them. */
  label?: string;
  tabIndex?: number;
  onClick?: () => void;
  children: ReactNode;
}

export type PathFile = Pick<FileChange, 'path'> & Partial<Pick<FileChange, 'kind' | 'old_path'>>;

export interface FlatFilesProps<File extends PathFile> {
  label: string;
  files: File[];
  selected: string | null;
  onSelect?: (file: File) => void;
  note?: (file: File) => ReactNode;
  actions?: (file: File, tabIndex: number) => ReactNode;
  menu?: (file: File) => MenuEntry[];
  /** Files can go from one list to another of the same name. */
  flock?: string;
}

/**
 * `tag` is the yellow of tags, the same in both interfaces. `over` is for what
 * was cancelled or left out: quieter than `plain`. `decide` waits for the user
 * among other labels with a coloured ground, so it has one in both interfaces.
 */
export type Tone = 'good' | 'active' | 'plain' | 'over' | 'warning' | 'decide' | 'problem' | 'open' | 'tag' | 'current';

/** A warning without a picture was grey in one interface, because only the picture is orange there. */
export const iconFor = (tone: Tone, icon?: LucideIcon) => icon ?? (tone === 'warning' ? TriangleAlert : undefined);

/**
 * What both interfaces build in their own way. Larger parts, such as the
 * signing settings, are written once with these and look at home in each.
 */
export interface Kit {
  Button: ComponentType<ButtonProps>;
  /** Only a picture. The label is read aloud and shown on hover. */
  IconButton: ComponentType<{
    icon: LucideIcon;
    label: string;
    /** Shown on hover instead of the label, such as why it cannot be pressed. */
    title?: string;
    busy?: boolean;
    disabled?: boolean;
    disabledReason?: string;
    pressed?: boolean;
    'aria-haspopup'?: 'menu';
    'aria-expanded'?: boolean;
    'aria-controls'?: string;
    /** -1 where the arrow keys lead to it instead of Tab. */
    tabIndex?: number;
    onClick: (event: MouseEvent<HTMLButtonElement>) => void;
  }>;
  /** In the middle of the window, on top of everything else. */
  Window: ComponentType<{
    title: string;
    /** For something to read, such as a file. */
    wide?: boolean;
    /** A click beside it does not close it: it warns, came up by itself, or is at work. */
    stays?: boolean;
    /** The `id` of what is read aloud together with the title. */
    describedBy?: string;
    /** A label at the end of the line of the title. */
    mark?: ReactNode;
    onClose: () => void;
    footer?: ReactNode;
    children: ReactNode;
  }>;
  Empty: ComponentType<{ icon: LucideIcon; title: string; children?: ReactNode }>;
  Files: <File extends PathFile>(props: FlatFilesProps<File>) => ReactNode;
  /** The letter for what happened to a file, as in the list of `Files`. */
  Kind: ComponentType<{ of: ChangeKind }>;
  Diff: ComponentType<{
    diff: FileDiff;
    /** Makes the numbers of the lines buttons, for a remark on a line. */
    onRemark?: (line: number) => void;
  }>;
  Field: ComponentType<{ label: string; hint?: ReactNode; children: ReactNode }>;
  /** A name on the left and a control on the right. */
  Choice: ComponentType<{ label: string; hint?: ReactNode; children: ReactNode }>;
  /** `mark` is a label at the end of the line of the title. A long title gives way to it. */
  Card: ComponentType<{ title?: string; mark?: ReactNode; children: ReactNode }>;
  Tag: ComponentType<{ tone?: Tone; icon?: LucideIcon; title?: string; children: ReactNode }>;
  /** What a model wrote and somebody has to check: light yellow, with "≈". */
  Claim: ComponentType<{ children: ReactNode }>;
  /** Something the user should know before going on. */
  Note: ComponentType<{ children: ReactNode }>;
  /** `open` unfolds it from outside, for example because a search found something in it. */
  Disclose: ComponentType<{ summary: string; open?: boolean; onOpen?: () => void; children: ReactNode }>;
  Loading: ComponentType<{ label?: string }>;
  Problem: ComponentType<{ error: ApiError; onRetry?: () => void }>;
  Views: ComponentType<{
    label: string;
    value: string;
    options: { id: string; label: ReactNode }[];
    onChange: (id: string) => void;
  }>;
  /** A list or form on the left and what is chosen on the right. */
  /** `head` stands above both sides, so that it keeps its place whatever they show. */
  Panes: ComponentType<{ head?: ReactNode; left: ReactNode; right: ReactNode; rightKey?: string; rightLabel?: string }>;
  /** One thing that needs the whole width. */
  Page: ComponentType<{ label: string; children: ReactNode }>;
  /** Brings the right side forward where only one side fits. */
  useShowRight: () => () => void;
  Rows: ComponentType<{ label: string; children: ReactNode }>;
  Row: ComponentType<{ current: boolean; onOpen: () => void; title: string; marks?: ReactNode; note?: ReactNode }>;
  /** Class names. */
  names: {
    input: string;
    check: string;
    muted: string;
    /** Says that a list has nothing in it. */
    none: string;
    mono: string;
    raw: string;
    row: string;
    stack: string;
    menu: string;
    /** A link that looks like an `IconButton`. */
    iconLink: string;
  };
}

const Context = createContext<Kit | null>(null);

// Older file views supply a labelled X and the word "Close" to Button.
// Keep their accessible file name without drawing a second, text-based close control.
function withFileClose(Button: Kit['Button']): Kit['Button'] {
  return function Action(props) {
    if (props.icon === X && props.kind === 'quiet' && props.label && props.onClick &&
        !props.disabled && !props.busy && !props.disabledReason && !props.type && !props.first && props.tabIndex === undefined) {
      return <CloseButton label={props.label} onClick={props.onClick} />;
    }
    return <Button {...props} />;
  };
}

export function KitProvider({ value, children }: { value: Kit; children?: ReactNode }) {
  const kit = useMemo(() => ({ ...value, Button: withFileClose(value.Button) }), [value]);
  return <Context value={kit}>{children}</Context>;
}

export function useKit(): Kit {
  const kit = useContext(Context);
  if (!kit) throw new Error('KitProvider is missing');
  return kit;
}
