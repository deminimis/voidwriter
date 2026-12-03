<script lang="ts">
  import { onMount } from 'svelte';
  import { EditorState, TextSelection } from 'prosemirror-state';
  import { EditorView } from 'prosemirror-view';
  import { defaultMarkdownParser, defaultMarkdownSerializer, schema } from 'prosemirror-markdown';
  import { baseKeymap, chainCommands, setBlockType, toggleMark, wrapIn } from 'prosemirror-commands';
  import { history, redo, undo } from 'prosemirror-history';
  import { keymap } from 'prosemirror-keymap';
  import { liftListItem, sinkListItem, splitListItem, wrapInList } from 'prosemirror-schema-list';
  import 'prosemirror-view/style/prosemirror.css';
  import type { Cursor, WritingView } from './desktop';
  import { alignWritingLine, paintWritingWindow, sameCursor, scrollPadding } from './writingView';
  import { unsupportedMarkdown } from './formattedMode';

  let { text, cursor, view, typingGuide, spellcheck, readOnly, controls, onchange, oncursor, onfallback }: {
    text: string;
    cursor: Cursor;
    view: WritingView;
    typingGuide: number;
    spellcheck: boolean;
    readOnly: boolean;
    controls: boolean;
    onchange: (text: string, cursor: Cursor) => void;
    oncursor: (cursor: Cursor) => void;
    onfallback: (reason: string) => void;
  } = $props();

  let scroller: HTMLDivElement;
  let frame: HTMLDivElement;
  let editor: EditorView | undefined;
  let currentText = '';
  let positions: number[] = [];
  let last: Cursor | undefined;
  let browsing = false;
  let selecting = false;
  let tickId = 0;
  let marks = $state({ strong: false, em: false, code: false });

  const keys = {
    'Mod-b': toggleMark(schema.marks.strong),
    'Mod-i': toggleMark(schema.marks.em),
    'Mod-z': undo,
    'Mod-y': redo,
    'Shift-Mod-z': redo,
    Enter: chainCommands(splitListItem(schema.nodes.list_item), baseKeymap.Enter),
    Tab: sinkListItem(schema.nodes.list_item),
    'Shift-Tab': liftListItem(schema.nodes.list_item),
  };
  const actions = [
    { label: 'Bold', symbol: 'B', command: keys['Mod-b'], mark: 'strong' },
    { label: 'Italic', symbol: 'I', command: keys['Mod-i'], mark: 'em' },
    { label: 'Heading', symbol: 'H', command: setBlockType(schema.nodes.heading, { level: 2 }) },
    { label: 'Paragraph', symbol: '¶', command: setBlockType(schema.nodes.paragraph) },
    { label: 'Bulleted list', symbol: '• List', command: wrapInList(schema.nodes.bullet_list) },
    { label: 'Quote', symbol: '❝', command: wrapIn(schema.nodes.blockquote) },
    { label: 'Inline code', symbol: '</>', command: toggleMark(schema.marks.code), mark: 'code' },
  ] as const;

  function sourceBlocks(markdown: string) {
    const lines = [0];
    for (let index = markdown.indexOf('\n'); index >= 0; index = markdown.indexOf('\n', index + 1)) lines.push(index + 1);
    const tokens: { level: number; map: [number, number] | null }[] = defaultMarkdownParser.tokenizer.parse(markdown, {});
    return tokens.flatMap(token => token.level === 0 && token.map ? [lines[token.map[0]]] : []);
  }

  function buildState(markdown: string) {
    const unsupported = unsupportedMarkdown(markdown);
    if (unsupported) throw new Error(unsupported);
    currentText = markdown;
    positions = sourceBlocks(markdown);
    return EditorState.create({
      schema,
      doc: defaultMarkdownParser.parse(markdown),
      plugins: [history(), keymap(keys), keymap(baseKeymap)],
    });
  }

  export function selection(): Cursor {
    if (!editor || !scroller) return cursor;
    const { selection, doc } = editor.state;
    const start = selection.$from;
    const end = selection.$to;
    return {
      start: start.pos <= 1 ? 0 : positions[start.index(0)] ?? currentText.length,
      end: end.pos >= doc.content.size - 1 ? currentText.length : positions[end.index(0)] ?? currentText.length,
      scrollTop: cursor.scrollTop,
      formatted: { start: selection.from, end: selection.to, scrollTop: Math.round(scroller.scrollTop) },
    };
  }

  export function select(target: Cursor, focus = true, restore = false) {
    if (!editor) return;
    const { doc } = editor.state;
    const selected = restore ? target.formatted : undefined;
    let anchor = 1;
    if (!selected && target.start > 0) {
      let block = positions.length - 1;
      while (block > 0 && positions[block] > target.start) block--;
      if (target.start >= currentText.length) anchor = Math.max(1, doc.content.size - 1);
      else doc.forEach((_node, offset, index) => { if (index === block) anchor = offset + 1; });
    }
    const limit = (pos: number) => Math.min(Math.max(0, pos), doc.content.size);
    selecting = true;
    browsing = false;
    editor.dispatch(editor.state.tr.setSelection(TextSelection.between(doc.resolve(limit(selected?.start ?? anchor)),
      doc.resolve(limit(selected?.end ?? anchor)))));
    selecting = false;
    if (focus) editor.focus();
    if (selected) {
      scroller.scrollTop = selected.scrollTop;
      paint(false);
    } else {
      if (!view.typewriter) {
        const caret = bands().caret;
        if (caret.top < 0) scroller.scrollTop += caret.top;
        else if (caret.bottom > scroller.clientHeight) scroller.scrollTop += caret.bottom - scroller.clientHeight;
      }
      paint(view.typewriter);
    }
    report();
  }

  function report() {
    if (!editor || selecting) return;
    const next = selection();
    if (last && sameCursor(next, last)) return;
    last = next;
    oncursor(next);
  }

  function bands() {
    const target = editor!;
    const selection = target.state.selection;
    const rect = target.coordsAtPos(selection.head);
    const origin = scroller.getBoundingClientRect().top;
    const line = parseFloat(getComputedStyle(target.dom).lineHeight);
    const top = (rect.top + rect.bottom - line) / 2 - origin;
    let paragraph = { top, bottom: top + line };
    if (view.paragraphFocus) {
      for (let depth = selection.$head.depth; depth > 0; depth--) {
        if (!selection.$head.node(depth).isTextblock) continue;
        const element = target.nodeDOM(selection.$head.before(depth));
        if (element instanceof HTMLElement) {
          const bounds = element.getBoundingClientRect();
          paragraph = { top: bounds.top - origin, bottom: bounds.bottom - origin };
        }
        break;
      }
    }
    return { line, paragraph, caret: { top, bottom: top + line } };
  }

  function paint(align: boolean) {
    if (!editor || !scroller) return;
    if (!align && (browsing || view.contextMode === 'show' || (!view.focusLines && !view.paragraphFocus))) {
      scroller.removeAttribute('data-writing-window');
      return;
    }
    const { line, caret, paragraph } = bands();
    const before = scroller.scrollTop;
    if (align) alignWritingLine(scroller, view, caret, line);
    const delta = scroller.scrollTop - before;
    paintWritingWindow(scroller, view, { top: caret.top - delta, bottom: caret.bottom - delta },
      { top: paragraph.top - delta, bottom: paragraph.bottom - delta }, line);
  }

  function resize() {
    if (!editor || !scroller) return;
    const padding = scrollPadding(scroller, view, parseFloat(getComputedStyle(editor.dom).lineHeight));
    editor.dom.style.paddingTop = padding.top + 'px';
    editor.dom.style.paddingBottom = padding.bottom + 'px';
    paint(false);
  }

  $effect(() => { if (view) resize(); });
  $effect(() => {
    const next = text;
    if (editor && next !== currentText) {
      try { editor.updateState(buildState(next)); select(cursor, false, true); }
      catch (error) { onfallback((error as Error).message); }
    }
  });
  $effect(() => {
    const editable = !readOnly;
    const spelling = String(spellcheck);
    editor?.setProps({ editable: () => editable, attributes: { 'aria-label': 'Formatted document body', role: 'textbox', 'aria-multiline': 'true', spellcheck: spelling } });
  });

  onMount(() => {
    try {
      const state = buildState(text);
      editor = new EditorView(frame, {
        state,
        editable: () => !readOnly,
        attributes: { 'aria-label': 'Formatted document body', role: 'textbox', 'aria-multiline': 'true', spellcheck: String(spellcheck) },
        handleClick: (_view, _position, event) => {
          if (!(event.target instanceof Element) || !event.target.closest('a')) return false;
          event.preventDefault();
          return true;
        },
        dispatchTransaction(transaction) {
          const host = editor;
          if (!host) return;
          const next = host.state.apply(transaction);
          host.updateState(next);
          const active = next.storedMarks ?? next.selection.$from.marks();
          marks = { strong: !!schema.marks.strong.isInSet(active), em: !!schema.marks.em.isInSet(active), code: !!schema.marks.code.isInSet(active) };
          if (transaction.docChanged || transaction.selectionSet) browsing = false;
          if (transaction.docChanged) {
            currentText = defaultMarkdownSerializer.serialize(next.doc);
            positions = sourceBlocks(currentText);
            last = selection();
            onchange(currentText, last);
          }
          if (!selecting) {
            cancelAnimationFrame(tickId);
            tickId = requestAnimationFrame(() => { paint(view.typewriter); report(); });
          }
        },
      });
      resize();
      select(cursor, true, true);
      const observer = new ResizeObserver(resize);
      observer.observe(scroller);
      return () => {
        observer.disconnect();
        cancelAnimationFrame(tickId);
        editor?.destroy();
        editor = undefined;
      };
    } catch (error) {
      onfallback((error as Error).message);
    }
  });
</script>

<div class="formatted-editor">
  {#if controls}
    <div class="format-controls" role="group" aria-label="Text formatting">
      {#each actions as action}
        <button class="quiet-button" aria-label={action.label} title={action.label} disabled={readOnly}
          aria-pressed={'mark' in action ? marks[action.mark] : undefined}
          onmousedown={event => event.preventDefault()} onclick={() => {
            if (editor) {
              action.command(editor.state, editor.dispatch, editor);
              editor.focus();
            }
          }}>{action.symbol}</button>
      {/each}
    </div>
  {/if}
  <div class="formatted-scroll writing-window" class:typing-guide={typingGuide > 0} style:--typing-guide={typingGuide + 'px'}
    bind:this={scroller} onscroll={() => { paint(false); report(); }} onwheel={() => { browsing = true; paint(false); }}>
    <div bind:this={frame}></div>
  </div>
</div>

<style>
  .formatted-editor { display: flex; flex-direction: column; flex: 1; min-height: 0; }
  .format-controls { display: flex; flex-wrap: wrap; gap: 4px; margin-bottom: 10px; }
  .format-controls button { min-width: 30px; }
  .formatted-scroll { flex: 1; min-height: 0; overflow: auto; }
  .formatted-scroll :global(.ProseMirror) {
    font: var(--editor-font-size) / var(--editor-leading) var(--editor-font-family);
    caret-color: var(--accent);
    padding-inline: 2px 12px;
    overflow-wrap: break-word;
    min-height: 100%;
    outline: none;
  }
  .formatted-scroll.typing-guide:focus-within { box-shadow: calc(-1 * var(--typing-guide)) 0 var(--line-strong); }
  .formatted-scroll :global(.ProseMirror > :first-child) { margin-top: 0; }
  .formatted-scroll :global(.ProseMirror :is(h1,h2,h3,h4,h5,h6)) { line-height: 1.3; }
  .formatted-scroll :global(.ProseMirror blockquote) { border-inline-start: 2px solid var(--line-strong); margin-inline: 0; padding-inline: .75em 0; }
  .formatted-scroll :global(.ProseMirror pre) { overflow-x: auto; background: var(--hover); padding: .6em; line-height: 1.45; }
  .formatted-scroll :global(.ProseMirror a) { color: var(--accent-ink); }
  .formatted-scroll :global(.ProseMirror img) { max-width: 100%; }
  @media (forced-colors: active) { .formatted-scroll:focus-within { outline: 1px solid Highlight; outline-offset: -1px; } }
</style>
