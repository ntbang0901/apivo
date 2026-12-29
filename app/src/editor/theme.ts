import { HighlightStyle, syntaxHighlighting } from '@codemirror/language';
import { EditorView } from '@codemirror/view';
import { tags } from '@lezer/highlight';

/**
 * Highlighter yellow, the same in every theme: no theme uses it as a text color, so matches do not blend with
 * strings or numbers in JSON.
 */
export const MATCH = '#ffd43b';
/** Text of the current match. */
export const MATCH_INK = '#1d1a10';
/** Percent of yellow mixed into the background of the other matches. */
export const MATCH_TINT = 30;
const MATCH_EDGE = `color-mix(in srgb, ${MATCH} 60%, var(--text))`;

/** Colors come from CSS variables, so switching light and dark does not rebuild the editor. */
const look = EditorView.theme({
  '&': { height: '100%', color: 'var(--text)', fontSize: 'var(--code-size)' },
  '&.cm-focused': { outline: 'none' },
  '.cm-scroller': { fontFamily: 'var(--code-font)', lineHeight: '1.6' },
  '.cm-content': { padding: '6px 0', caretColor: 'var(--text)' },
  // The indent rule starts exactly where text starts, after the line's left padding.
  '.cm-line.cm-guides': { backgroundRepeat: 'no-repeat', backgroundPosition: '6px 0' },
  '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--text)', borderLeftWidth: '1.5px' },
  '&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground':
    { background: 'var(--selection)' },
  '.cm-activeLine': { backgroundColor: 'color-mix(in srgb, var(--surface-2) 60%, transparent)' },
  '.cm-gutters': {
    border: 'none',
    backgroundColor: 'var(--surface)',
    color: 'var(--text-3)',
  },
  '.cm-activeLineGutter': { backgroundColor: 'transparent', color: 'var(--text)' },
  '.cm-lineNumbers .cm-gutterElement': { padding: '0 6px 0 12px', minWidth: '34px' },
  '.cm-foldGutter .cm-gutterElement': { padding: '0 4px', cursor: 'default' },
  '.cm-foldPlaceholder': {
    margin: '0 3px',
    padding: '0 6px',
    border: 'none',
    borderRadius: 'var(--radius-sm)',
    backgroundColor: 'var(--surface-3)',
    color: 'var(--text-2)',
  },
  '.cm-matchingBracket, &.cm-focused .cm-matchingBracket': {
    backgroundColor: 'var(--surface-3)',
    outline: '1px solid var(--border-strong)',
  },
  '.cm-nonmatchingBracket, &.cm-focused .cm-nonmatchingBracket': { color: 'var(--error)' },
  '.cm-selectionMatch': { backgroundColor: 'var(--surface-3)' },
  // Syntax colors on a yellow background have too little contrast in some themes, so matched text uses the
  // plain text color.
  '.cm-searchMatch': {
    borderRadius: '2px',
    backgroundColor: `color-mix(in srgb, ${MATCH} ${MATCH_TINT}%, transparent)`,
  },
  '.cm-searchMatch, .cm-searchMatch *': { color: 'var(--text) !important' },
  // A `{{variable}}` inside has its own background, so the whole background has to be overridden.
  '.cm-searchMatch-selected, .cm-searchMatch-selected *': {
    backgroundColor: `${MATCH} !important`,
    boxShadow: 'none !important',
    color: `${MATCH_INK} !important`,
  },
  '.cm-searchMatch-selected': { boxShadow: `0 0 0 1px ${MATCH_EDGE} !important` },
  '.cm-findZone': { backgroundColor: 'color-mix(in srgb, var(--highlight) 12%, transparent)' },
  '.cm-ruler': {
    position: 'absolute',
    zIndex: '5',
    top: '0',
    right: '0',
    bottom: '0',
    width: '12px',
    pointerEvents: 'none',
  },
  '.cm-ruler i': {
    position: 'absolute',
    right: '2px',
    width: '6px',
    height: '3px',
    borderRadius: '1px',
    backgroundColor: `color-mix(in srgb, ${MATCH_EDGE} 60%, transparent)`,
    cursor: 'pointer',
    pointerEvents: 'auto',
  },
  '.cm-ruler i:hover, .cm-ruler i[data-kind=now]': {
    right: '1px',
    width: '9px',
    backgroundColor: MATCH_EDGE,
  },
  '.cm-ruler i[data-kind=wrong]': { backgroundColor: 'var(--error)' },
  '.cm-placeholder': { color: 'var(--text-3)' },
  '.cm-tooltip': {
    border: '1px solid var(--border)',
    borderRadius: 'var(--radius)',
    backgroundColor: 'var(--surface)',
    boxShadow: 'var(--shadow-2)',
    color: 'var(--text)',
  },
  '.cm-tooltip.cm-tooltip-autocomplete > ul': {
    fontFamily: 'var(--code-font)',
    maxHeight: '260px',
  },
  '.cm-tooltip.cm-tooltip-autocomplete > ul > li': { padding: '3px 8px' },
  '.cm-tooltip-autocomplete ul li[aria-selected]': {
    backgroundColor: 'var(--accent-soft)',
    color: 'var(--text)',
  },
  '.cm-completionDetail': { marginLeft: '12px', color: 'var(--text-3)', fontStyle: 'normal' },
  '.cm-completionMatchedText': { color: 'var(--accent)', textDecoration: 'none' },
  '.cm-tooltip.cm-completionInfo': { padding: '6px 9px', maxWidth: '360px' },
  '.cm-diagnostic': {
    marginLeft: '0',
    padding: '5px 8px',
    fontFamily: 'var(--font)',
    fontSize: 'var(--text-sm)',
  },
  '.cm-diagnostic-error': { borderLeft: '3px solid var(--error)' },
  '.cm-diagnosticAction': {
    height: '22px',
    border: '1px solid var(--border-strong)',
    borderRadius: 'var(--radius-sm)',
    backgroundColor: 'var(--surface)',
    color: 'var(--text)',
    font: 'inherit',
  },
  '.cm-diagnosticAction:hover': { backgroundColor: 'var(--surface-2)' },
  '.cm-panels': { backgroundColor: 'var(--surface-2)', color: 'var(--text)' },
  // The find box floats over the text instead of pushing it down.
  '.cm-panels.cm-panels-top': {
    position: 'absolute',
    zIndex: '6',
    top: '0',
    right: '14px',
    left: 'auto',
    display: 'flex',
    maxWidth: 'calc(100% - 28px)',
    maxHeight: '100%',
    border: 'none',
    backgroundColor: 'transparent',
  },
  // In an editor shorter than the find box the box scrolls, rather than losing its last row.
  '.cm-panels-top > *': { display: 'flex', minWidth: '0' },
  '.cm-panels.cm-panels-bottom': { borderTop: '1px solid var(--border)' },
});

const colors = HighlightStyle.define([
  { tag: [tags.propertyName, tags.definition(tags.propertyName)], color: 'var(--syntax-key)' },
  { tag: [tags.string, tags.special(tags.string), tags.regexp], color: 'var(--syntax-string)' },
  { tag: tags.number, color: 'var(--syntax-number)' },
  { tag: [tags.bool, tags.null, tags.atom], color: 'var(--syntax-atom)' },
  {
    tag: [tags.keyword, tags.operatorKeyword, tags.modifier, tags.controlKeyword],
    color: 'var(--syntax-keyword)',
  },
  { tag: [tags.comment, tags.docComment], color: 'var(--syntax-comment)', fontStyle: 'italic' },
  { tag: [tags.tagName, tags.angleBracket], color: 'var(--syntax-tag)' },
  { tag: [tags.attributeName, tags.typeName, tags.className], color: 'var(--syntax-attribute)' },
  { tag: tags.attributeValue, color: 'var(--syntax-string)' },
  {
    tag: [tags.function(tags.variableName), tags.function(tags.propertyName)],
    color: 'var(--syntax-key)',
  },
  { tag: tags.heading, fontWeight: '700' },
  { tag: tags.strong, fontWeight: '700' },
  { tag: tags.emphasis, fontStyle: 'italic' },
  { tag: tags.link, color: 'var(--accent)', textDecoration: 'underline' },
  { tag: tags.invalid, color: 'var(--error)' },
]);

export const editorTheme = [look, syntaxHighlighting(colors)];
