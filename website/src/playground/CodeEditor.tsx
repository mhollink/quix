import { useEffect, useRef, forwardRef, useImperativeHandle } from 'react';
import { Compartment, EditorState, Transaction, type Range } from '@codemirror/state';
import {
  EditorView, ViewPlugin, Decoration, type DecorationSet, type ViewUpdate,
  drawSelection, highlightActiveLine, highlightActiveLineGutter, highlightSpecialChars,
  keymap, lineNumbers,
} from '@codemirror/view';
import { history, historyKeymap, defaultKeymap, insertNewline } from '@codemirror/commands';
import { searchKeymap, highlightSelectionMatches } from '@codemirror/search';
import { HighlightStyle, syntaxHighlighting } from '@codemirror/language';
import { tags } from '@lezer/highlight';
import { quixLanguage, labelTag } from './editor-language';
import { characterCount, lineLimit } from './project';

export type EditorHandle = { insert: (text: string) => void; goToLine: (line: number) => void };
type Props = {
  source: string;
  readOnly: boolean;
  onChange: (source: string) => void;
  onPosition: (line: number, column: number, length: number) => void;
};

const highlight = HighlightStyle.define([
  { tag: labelTag, color: '#a5b1a6' },
  { tag: tags.keyword, color: '#d9acff' },
  { tag: tags.typeName, color: '#f3d9a1' },
  { tag: tags.bool, color: '#f78c6c' },
  { tag: tags.number, color: '#f78c6c' },
  { tag: tags.string, color: '#c4e3a9' },
  { tag: tags.variableName, color: '#9fdddf' },
  { tag: tags.operator, color: '#efc77d' },
  { tag: tags.comment, color: '#a0b0a1', fontStyle: 'italic' },
]);

// Draw an advisory warning, not a formatter. No text is altered, including
// the mandatory line numbers, tabs, whitespace or final newline.
const longLine = Decoration.line({ class: 'cm-quix-overlong' });
const overlong = ViewPlugin.fromClass(class {
  decorations: DecorationSet;
  constructor(view: EditorView) { this.decorations = this.build(view); }
  update(update: ViewUpdate) {
    if (update.docChanged || update.viewportChanged) this.decorations = this.build(update.view);
  }
  build(view: EditorView): DecorationSet {
    const ranges: Range<Decoration>[] = [];
    for (const { from, to } of view.visibleRanges) {
      for (let position = from; position <= to;) {
        const line = view.state.doc.lineAt(position);
        if (characterCount(line.text) > lineLimit) ranges.push(longLine.range(line.from));
        position = line.to + 1;
      }
    }
    return Decoration.set(ranges, true);
  }
}, { decorations: (instance) => instance.decorations });

const theme = EditorView.theme({
  '&': { height: '100%', color: '#e7ece3', background: '#101914', fontSize: '13px' },
  '.cm-scroller': { fontFamily: 'ui-monospace, SFMono-Regular, Consolas, monospace', lineHeight: '1.65', overflow: 'auto' },
  '.cm-content': {
    padding: '0.75rem 0', caretColor: '#f3d9a1',
    // CodeMirror's line padding is 4px. Keep the 72-column ruler in the
    // scrolling content (not a fixed overlay that misaligns on mobile).
    minWidth: 'calc(72ch + 9px)',
    backgroundImage: 'linear-gradient(to right, transparent calc(72ch + 4px), #67745c calc(72ch + 4px), #67745c calc(72ch + 5px), transparent calc(72ch + 5px))',
  },
  '.cm-line': { padding: '0 4px' },
  '.cm-gutters': { color: '#9bad9e', background: '#19241e', border: 'none' },
  '.cm-activeLine': { background: '#27362b66' },
  '.cm-activeLineGutter': { background: '#27362b', color: '#f3d9a1' },
  '.cm-selectionBackground, &.cm-focused .cm-selectionBackground, ::selection': { background: '#526b58 !important' },
  '.cm-cursor': { borderLeftColor: '#f3d9a1' },
  '.cm-quix-overlong': { background: '#78372a55', boxShadow: 'inset 3px 0 #f78c6c' },
  '&.cm-focused': { outline: 'none' },
  '.cm-panel': { background: '#24312a', color: '#edf2e8' },
  '.cm-panel input, .cm-panel button': { color: '#edf2e8', background: '#151d19', borderColor: '#687b6d' },
}, { dark: true });

function editable(value: boolean) {
  return [EditorState.readOnly.of(value), EditorView.editable.of(!value)];
}

// A CodeMirror instance owns its document; React synchronizes the one active
// source file via callbacks. Each file switch creates a fresh editor session.
export const CodeEditor = forwardRef<EditorHandle, Props>(function CodeEditor(props, ref) {
  const host = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const callbacks = useRef(props);
  callbacks.current = props;
  const readOnly = useRef(new Compartment());

  useEffect(() => {
    if (!host.current) return;
    const reportPosition = (view: EditorView) => {
      const cursor = view.state.selection.main.head;
      const line = view.state.doc.lineAt(cursor);
      callbacks.current.onPosition(line.number,
        characterCount(line.text.slice(0, cursor - line.from)) + 1, characterCount(line.text));
    };
    const view = new EditorView({
      parent: host.current,
      state: EditorState.create({
        doc: callbacks.current.source,
        extensions: [
          lineNumbers(), highlightActiveLineGutter(), highlightActiveLine(),
          highlightSpecialChars(), drawSelection(), history(), highlightSelectionMatches(),
          keymap.of([{ key: 'Enter', run: insertNewline }, ...defaultKeymap, ...historyKeymap, ...searchKeymap]),
          EditorState.tabSize.of(4),
          EditorView.contentAttributes.of({ 'aria-label': 'Quix source code', spellcheck: 'false' }),
          quixLanguage, syntaxHighlighting(highlight),
          theme, overlong, readOnly.current.of(editable(callbacks.current.readOnly)),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) callbacks.current.onChange(update.state.doc.toString());
            if (update.docChanged || update.selectionSet) reportPosition(update.view);
          }),
        ],
      }),
    });
    viewRef.current = view;
    reportPosition(view);
    return () => { view.destroy(); viewRef.current = null; };
  }, []);

  useEffect(() => {
    const view = viewRef.current;
    if (view && view.state.doc.toString() !== props.source) {
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: props.source },
        annotations: Transaction.addToHistory.of(false),
      });
    }
  }, [props.source]);

  useEffect(() => {
    viewRef.current?.dispatch({ effects: readOnly.current.reconfigure(editable(props.readOnly)) });
  }, [props.readOnly]);

  useImperativeHandle(ref, () => ({
    insert(text) {
      const view = viewRef.current;
      if (!view || view.state.readOnly) return;
      view.dispatch(view.state.replaceSelection(text));
      view.focus();
    },
    goToLine(number) {
      const view = viewRef.current;
      if (!view) return;
      const line = view.state.doc.line(Math.min(Math.max(1, number), view.state.doc.lines));
      view.dispatch({ selection: { anchor: line.from }, effects: EditorView.scrollIntoView(line.from, { y: 'center' }) });
      view.focus();
    },
  }), []);

  return <div ref={host} className="code-editor" />;
});
