import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import {
  bracketMatching,
  foldGutter,
  foldKeymap,
  HighlightStyle,
  indentOnInput,
  LanguageDescription,
  syntaxHighlighting,
} from '@codemirror/language';
import { languages } from '@codemirror/language-data';
import { highlightSelectionMatches, openSearchPanel, search, searchKeymap } from '@codemirror/search';
import { Annotation, Compartment, EditorState } from '@codemirror/state';
import {
  drawSelection,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
} from '@codemirror/view';
import { tags } from '@lezer/highlight';
import { useEffect, useRef } from 'react';
import { useI18n } from '../../i18n';
import { useFindable } from '../../logic/find';

interface Props {
  path: string;
  text: string;
  editable: boolean;
  /** Long lines continue below, as in texts. */
  wrap?: boolean;
  onChange?: (text: string) => void;
  onSave?: () => void;
  /** Where the selection begins and ends. Both are the same without one. */
  onSelect?: (from: number, to: number) => void;
}

/** Marks changes that nobody typed. */
const FROM_OUTSIDE = Annotation.define<boolean>();

/** Few colours, taken from the interface, so both themes fit by themselves. */
const COLOURS = HighlightStyle.define([
  { tag: [tags.keyword, tags.modifier, tags.operatorKeyword, tags.tagName], color: 'var(--code-keyword)' },
  { tag: [tags.string, tags.special(tags.string), tags.regexp, tags.url], color: 'var(--code-string)' },
  { tag: [tags.number, tags.bool, tags.null, tags.atom, tags.escape], color: 'var(--code-value)' },
  { tag: [tags.typeName, tags.className, tags.namespace, tags.macroName, tags.attributeName], color: 'var(--code-type)' },
  { tag: [tags.comment, tags.meta], color: 'var(--code-quiet)' },
  { tag: tags.heading, fontWeight: '700' },
  { tag: tags.strong, fontWeight: '700' },
  { tag: tags.emphasis, fontStyle: 'italic' },
  { tag: tags.link, textDecoration: 'underline' },
]);

const LOOK = EditorView.theme({
  '&': { height: '100%', color: 'var(--code-ink)', backgroundColor: 'var(--code-ground)', fontSize: 'var(--code-size)' },
  // The frame around the editor shows the focus: this one would be covered.
  '&.cm-focused': { outline: 'none' },
  '.cm-scroller': { fontFamily: 'var(--code-font)', lineHeight: '1.6' },
  // `parts/scrollbars.css` does not reach in here.
  '.cm-scroller::-webkit-scrollbar': { width: 'var(--bar)', height: 'var(--bar)' },
  '.cm-scroller::-webkit-scrollbar-corner': { background: 'none' },
  '.cm-scroller::-webkit-scrollbar-thumb': {
    minWidth: '40px',
    minHeight: '40px',
    border: '3px solid transparent',
    borderRadius: '999px',
    background: 'var(--thumb) padding-box',
  },
  '.cm-scroller::-webkit-scrollbar-thumb:hover': { borderWidth: '2px', backgroundColor: 'var(--thumb-on)' },
  '.cm-gutters': { backgroundColor: 'var(--code-ground)', color: 'var(--code-quiet)', border: '0' },
  '.cm-activeLine, .cm-activeLineGutter': { backgroundColor: 'var(--code-line)' },
  '.cm-cursor': { borderLeftColor: 'var(--code-ink)' },
  '&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground': {
    backgroundColor: 'var(--code-selection)',
  },
  '.cm-selectionMatch, .cm-searchMatch': { backgroundColor: 'var(--code-match)' },
  '.cm-searchMatch-selected': { outline: '2px solid var(--code-focus)' },
  '&.cm-focused .cm-matchingBracket': { backgroundColor: 'var(--code-match)' },
  '.cm-foldPlaceholder': { backgroundColor: 'var(--code-line)', border: '0', color: 'inherit' },
  '.cm-panels': { backgroundColor: 'var(--code-panel)', color: 'var(--code-ink)', borderColor: 'var(--code-border)' },
  '.cm-panels input, .cm-panels button': {
    minHeight: '28px',
    border: '1px solid var(--code-control)',
    borderRadius: '6px',
    background: 'var(--code-ground)',
    color: 'inherit',
    font: 'inherit',
  },
});

/**
 * Shows and edits code. It lives in a shadow root: there its styles are style
 * sheets made by code, which the security policy of the page allows. A
 * `<style>` element would be blocked.
 */
export default function CodeEditor({ path, text, editable, wrap = false, onChange, onSave, onSelect }: Props) {
  const { t } = useI18n();
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView>(null);
  const parts = useRef({ language: new Compartment(), mode: new Compartment() });
  const calls = useRef({ onChange, onSave, onSelect });
  calls.current = { onChange, onSave, onSelect };
  useFindable(host, {
    slot: 'editor',
    kind: 'editor',
    priority: 10,
    fileKey: path,
    open: () => (view.current ? openSearchPanel(view.current) : false),
  });

  const mode = () => [
    EditorState.readOnly.of(!editable),
    EditorView.contentAttributes.of({
      'aria-label': t(editable ? 'file.edit_label' : 'file.view_label', { path }),
      'aria-readonly': String(!editable),
    }),
  ];
  useEffect(() => {
    const root = host.current!.shadowRoot ?? host.current!.attachShadow({ mode: 'open' });
    const made = new EditorView({
      root,
      parent: root,
      state: EditorState.create({
        doc: text,
        extensions: [
          lineNumbers(),
          foldGutter(),
          highlightActiveLineGutter(),
          highlightSpecialChars(),
          history(),
          drawSelection(),
          indentOnInput(),
          bracketMatching(),
          highlightActiveLine(),
          highlightSelectionMatches(),
          search({ top: true }),
          syntaxHighlighting(COLOURS),
          LOOK,
          wrap ? EditorView.lineWrapping : [],
          EditorState.phrases.of(phrases(t)),
          keymap.of([
            { key: 'Mod-s', preventDefault: true, run: () => (calls.current.onSave?.(), true) },
            ...defaultKeymap,
            ...searchKeymap,
            ...historyKeymap,
            ...foldKeymap,
            // Escape and then Tab leads out, so the keyboard is never trapped.
            indentWithTab,
          ]),
          EditorView.updateListener.of((update) => {
            const typed = update.transactions.some((item) => !item.annotation(FROM_OUTSIDE));
            if (update.docChanged && typed) calls.current.onChange?.(update.state.doc.toString());
            const { from, to } = update.state.selection.main;
            if (update.selectionSet || update.docChanged) calls.current.onSelect?.(from, to);
          }),
          parts.current.mode.of(mode()),
          parts.current.language.of([]),
        ],
      }),
    });
    view.current = made;
    let current = true;
    const found = LanguageDescription.matchFilename(languages, path.slice(path.lastIndexOf('/') + 1));
    // Each language is loaded when it is needed. Without it, there is no colour.
    void found?.load().then(
      (language) => current && made.dispatch({ effects: parts.current.language.reconfigure(language) }),
      () => undefined,
    );
    return () => {
      current = false;
      made.destroy();
    };
  }, [path, wrap, t]);

  useEffect(() => {
    view.current?.dispatch({ effects: parts.current.mode.reconfigure(mode()) });
    if (editable) view.current?.focus();
  }, [editable, path, t]);

  // The file changed elsewhere, or a change was thrown away.
  useEffect(() => {
    const now = view.current;
    if (!now || now.state.doc.toString() === text) return;
    now.dispatch({ changes: { from: 0, to: now.state.doc.length, insert: text }, annotations: FROM_OUTSIDE.of(true) });
  }, [text]);
  return <div className="code-editor" ref={host} data-editable={editable || undefined} />;
}

const phrases = (t: (key: string) => string) => ({
  Find: t('editor.find'),
  Replace: t('editor.replace_with'),
  next: t('editor.next'),
  previous: t('editor.previous'),
  all: t('editor.all'),
  'match case': t('editor.match_case'),
  regexp: t('editor.regexp'),
  'by word': t('editor.by_word'),
  replace: t('editor.replace'),
  'replace all': t('editor.replace_all'),
  close: t('common.close'),
  'current match': t('editor.current_match'),
  'on line': t('editor.on_line'),
  'replaced $ matches': t('editor.replaced'),
  'Go to line': t('editor.go_to_line'),
  go: t('editor.go'),
  'Fold line': t('editor.fold'),
  'Unfold line': t('editor.unfold'),
});
