import {
  useCallback, useLayoutEffect, useMemo, useRef, useState,
  type CompositionEvent, type InputHTMLAttributes, type RefObject, type TextareaHTMLAttributes,
} from 'react';
import { WHILE_TYPING, tooLong } from '../lib/codeSize';
import type { Piece } from '../lib/highlight';
import { markdownCode, markdownPieces, needsHighlighter, syntaxPieces, type Syntax } from '../lib/textCode';
import { Pieces, useHighlighter } from './code';
import './writingField.css';

type Field = HTMLInputElement | HTMLTextAreaElement;
const COMMAND: Syntax = { kind: 'command' };
const ENV: Syntax = { kind: 'named', name: '.env' };

function useWriting<Element extends Field>(node: RefObject<Element | null>, value: string, enabled: boolean, syntax?: Syntax) {
  const mirror = useRef<HTMLSpanElement>(null);
  const [composing, setComposing] = useState(false);
  const text = useMemo(() => enabled && !composing && !tooLong(value, WHILE_TYPING)
    ? value.replace(/\r\n?/g, '\n') : '', [enabled, composing, value]);
  const spans = useMemo(() => (text && !syntax ? markdownCode(text) : []), [text, syntax]);
  const highlighter = useHighlighter(Boolean(text) && (needsHighlighter(syntax) || spans.some((span) => needsHighlighter(span.syntax))));
  const pieces = useMemo(() => {
    if (!text || (!syntax && !spans.length)) return undefined;
    const painted = syntax ? syntaxPieces(text, syntax, highlighter) : markdownPieces(text, spans, highlighter);
    return painted.some((piece) => piece.kind) ? painted : undefined;
  }, [text, syntax, spans, highlighter]);

  const sync = useCallback(() => {
    if (!node.current || !mirror.current) return;
    mirror.current.scrollTop = node.current.scrollTop;
    mirror.current.scrollLeft = node.current.scrollLeft;
  }, [node]);

  useLayoutEffect(sync, [sync, pieces]);
  const painted = Boolean(pieces);
  useLayoutEffect(() => {
    if (!painted || !node.current) return;
    const sizes = new ResizeObserver(sync);
    sizes.observe(node.current);
    return () => sizes.disconnect();
  }, [node, painted, sync]);
  return { mirror, pieces, text, sync, setComposing };
}

function Mirror({ field, pieces, className, tail }: {
  field: RefObject<HTMLSpanElement | null>; pieces?: Piece[]; className?: string; tail?: boolean;
}) {
  if (!pieces) return null;
  return (
    <span ref={field} className={['writing__mirror', className].filter(Boolean).join(' ')} aria-hidden>
      <Pieces pieces={pieces} />
      {tail && '\u200b'}
    </span>
  );
}

interface TextProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  value: string;
  ref?: RefObject<HTMLTextAreaElement | null>;
  contents?: 'env';
}

/** The textarea remains the only control. The mirror paints colours over the very same text. */
export function WritingField({
  value, ref, contents, className, onScroll, onCompositionStart, onCompositionEnd, ...props
}: TextProps) {
  const own = useRef<HTMLTextAreaElement>(null);
  const node = ref ?? own;
  const { mirror, pieces, text, sync, setComposing } = useWriting(node, value, !props.disabled, contents === 'env' ? ENV : undefined);
  const composing = (active: boolean, listener?: (event: CompositionEvent<HTMLTextAreaElement>) => void) =>
    (event: CompositionEvent<HTMLTextAreaElement>) => {
      setComposing(active);
      listener?.(event);
    };
  return (
    <span className="writing" data-painted={pieces ? '' : undefined}>
      <textarea
        {...props}
        ref={node}
        className={className}
        value={value}
        onCompositionStart={composing(true, onCompositionStart)}
        onCompositionEnd={composing(false, onCompositionEnd)}
        onScroll={(event) => {
          sync();
          onScroll?.(event);
        }}
      />
      <Mirror field={mirror} pieces={pieces} className={className} tail={text.endsWith('\n')} />
    </span>
  );
}

interface CommandProps extends InputHTMLAttributes<HTMLInputElement> {
  value: string;
  command: boolean;
}

/** The MCP address and command share the native, single-line field. */
export function CommandField({ value, command, className, onScroll, onCompositionStart, onCompositionEnd, ...props }: CommandProps) {
  const node = useRef<HTMLInputElement>(null);
  const { mirror, pieces, sync, setComposing } = useWriting(node, value.replace(/[\r\n]/g, ''), command && !props.disabled, COMMAND);
  return (
    <span className="writing writing--line" data-painted={pieces ? '' : undefined}>
      <input
        {...props}
        ref={node}
        className={className}
        value={value}
        onCompositionStart={(event) => {
          setComposing(true);
          onCompositionStart?.(event);
        }}
        onCompositionEnd={(event) => {
          setComposing(false);
          onCompositionEnd?.(event);
        }}
        onScroll={(event) => {
          sync();
          onScroll?.(event);
        }}
      />
      <Mirror field={mirror} pieces={pieces} className={className} />
    </span>
  );
}
