import { align, type Row } from './align';
import { likeness } from './words';

/** A paragraph, heading, list item, table and so on. */
export interface Block {
  /** By this, two versions are compared. */
  key: string;
  html: string;
  /** Steps to the right, for lists inside lists. */
  indent?: number;
  /** A number or dot in front. No part of the key: numbers shift by themselves. */
  label?: string;
  /** Named above it: what the speaker says, or the numbers of a chart. */
  mark?: 'note' | 'chart';
}

const wordsIn = new WeakMap<Block, string>();

/** The words of a block. Kept, because a block is compared with many others. */
function textOf(block: Block): string {
  let text = wordsIn.get(block);
  if (text === undefined) {
    text = block.html.replace(/<[^>]*>/g, ' ');
    wordsIn.set(block, text);
  }
  return text;
}

export const alignBlocks = (before: Block[], after: Block[]): Row<Block>[] =>
  align(before, after, (block) => block.key, (one, two) => likeness(textOf(one), textOf(two)));
