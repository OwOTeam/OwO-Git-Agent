export interface TreeLine {
  depth: number;
  folder: boolean;
  open: boolean;
}

interface Actions<Line> {
  go: (line: Line | undefined) => void;
  toggle: (line: Line) => void;
  press: (line: Line) => void;
}

/** The keys of a tree, as every tree has them. Says whether the key meant something. */
export function treeKey<Line extends TreeLine>(key: string, rows: Line[], active: Line, { go, toggle, press }: Actions<Line>): boolean {
  const index = rows.indexOf(active);
  const parent = () => rows.slice(0, index).findLast((row) => row.depth < active.depth);
  const actions: Record<string, () => void> = {
    ArrowDown: () => go(rows[index + 1]),
    ArrowUp: () => go(rows[index - 1]),
    Home: () => go(rows[0]),
    End: () => go(rows.at(-1)),
    ArrowRight: () => {
      if (active.folder && !active.open) toggle(active);
      else if (active.folder) go(rows[index + 1]);
    },
    ArrowLeft: () => {
      if (active.folder && active.open) toggle(active);
      else go(parent());
    },
    Enter: () => press(active),
    ' ': () => press(active),
  };
  actions[key]?.();
  return key in actions;
}
