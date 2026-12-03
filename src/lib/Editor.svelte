<script lang="ts">
  import { onMount } from 'svelte';
  import type { Cursor, WritingView } from './desktop';
  import { alignWritingLine, paintWritingWindow, sameCursor, scrollPadding } from './writingView';

  let { text, cursor, view, typingGuide, spellcheck, readOnly, onchange, oncursor }: {
    text: string;
    cursor: Cursor;
    view: WritingView;
    typingGuide: number;
    spellcheck: boolean;
    readOnly: boolean;
    onchange: (text: string, cursor: Cursor) => void;
    oncursor: (cursor: Cursor) => void;
  } = $props();

  let frame: HTMLDivElement;
  let input: HTMLTextAreaElement;
  let mirror: HTMLDivElement;
  let before: Text;
  let after: Text;
  let marker: HTMLSpanElement;
  let lastCursor: Cursor | undefined;
  let inputEvents = 0;
  let browsing = false;

  export function selection(): Cursor {
    return { ...cursor, start: input.selectionStart, end: input.selectionEnd, scrollTop: Math.round(input.scrollTop) };
  }

  export function select(target: Cursor, focus = true, restore = false) {
    if (!input) return;
    if (focus) input.focus({ preventScroll: true });
    input.setSelectionRange(target.start, target.end);
    browsing = false;
    resize();
    if (restore && target.scrollTop != null) {
      input.scrollTop = target.scrollTop;
      paint(false);
    } else {
      reveal();
    }
    report();
  }

  export function replace(start: number, end: number, replacement: string) {
    input.focus();
    input.setSelectionRange(start, end);
    const previous = input.value;
    if (previous.slice(start, end) === replacement) return;
    const events = inputEvents;
    if (replacement) document.execCommand('insertText', false, replacement);
    else document.execCommand('delete');
    if (input.value === previous) input.setRangeText(replacement, start, end, 'end');
    if (inputEvents === events) handleInput();
  }

  function report(invalidateFormatted = false) {
    if (!input) return;
    const next = selection();
    if (invalidateFormatted) next.formatted = null;
    if (lastCursor && sameCursor(next, lastCursor)) return;
    lastCursor = next;
    oncursor(next);
  }

  function handleInput() {
    inputEvents++;
    browsing = false;
    paint(view.typewriter);
    const next = { ...selection(), formatted: null };
    lastCursor = next;
    onchange(input.value, next);
  }

  function handleSelection() {
    if (!input || !lastCursor || (lastCursor.start === input.selectionStart && lastCursor.end === input.selectionEnd)) return;
    browsing = false;
    paint(view.typewriter);
    report(true);
  }

  function measure(offset: number) {
    before.data = input.value.slice(0, offset);
    after.data = input.value.slice(offset);
    return marker.offsetTop;
  }

  function bounds() {
    const offset = input.selectionDirection === 'backward' ? input.selectionStart : input.selectionEnd;
    const top = measure(offset);
    const line = parseFloat(getComputedStyle(input).lineHeight);
    let start = top;
    let end = top + line;
    if (view.paragraphFocus && view.contextMode !== 'show') {
      const preceding = input.value.slice(0, offset);
      const following = input.value.slice(offset);
      const separators = /\n[ \t]*\n/g;
      let paragraphStart = 0;
      for (const separator of preceding.matchAll(separators)) paragraphStart = separator.index + separator[0].length;
      const next = /\n[ \t]*\n/.exec(following);
      start = measure(paragraphStart);
      end = measure(next ? offset + next.index : input.value.length) + line;
    }
    return { top, start, end, line };
  }

  function paint(align: boolean) {
    if (!input || !before || !marker) return;
    if (!align && (browsing || view.contextMode === 'show' || (!view.focusLines && !view.paragraphFocus))) {
      input.removeAttribute('data-writing-window');
      return;
    }
    const { top, start, end, line } = bounds();
    if (align) alignWritingLine(input, view, { top: top - input.scrollTop, bottom: top + line - input.scrollTop }, line);
    if (browsing) return;
    paintWritingWindow(input, view, { top: top - input.scrollTop, bottom: top + line - input.scrollTop },
      { top: start - input.scrollTop, bottom: end - input.scrollTop }, line);
  }

  function reveal() {
    if (view.typewriter) { paint(true); return; }
    const { top, line } = bounds();
    if (top < input.scrollTop) input.scrollTop = top;
    else if (top + line > input.scrollTop + input.clientHeight) input.scrollTop = top + line - input.clientHeight;
    paint(false);
  }

  function resize() {
    if (!input || !frame || !mirror) return;
    const padding = scrollPadding(input, view, parseFloat(getComputedStyle(input).lineHeight));
    frame.style.setProperty('--writing-padding-top', padding.top + 'px');
    frame.style.setProperty('--writing-padding-bottom', padding.bottom + 'px');
    mirror.style.width = input.clientWidth + 'px';
    paint(false);
  }

  $effect(() => { if (view) resize(); });

  onMount(() => {
    before = document.createTextNode('');
    after = document.createTextNode('');
    mirror.prepend(before);
    mirror.append(after);
    const observer = new ResizeObserver(resize);
    observer.observe(input);
    select(cursor, false, true);
    return () => observer.disconnect();
  });
</script>

<div bind:this={frame} class="editor-body" class:typing-guide={typingGuide > 0} style:--typing-guide={typingGuide + 'px'}>
  <textarea bind:this={input} class="writing-window" aria-label="Document body" placeholder="Start writing…"
    value={text} readonly={readOnly} oninput={handleInput} onselectionchange={handleSelection}
    onselect={handleSelection} onclick={handleSelection} onkeyup={handleSelection}
    onfocus={() => paint(false)} onscroll={() => { paint(false); report(); }}
    onwheel={() => { browsing = true; paint(false); }} {spellcheck}></textarea>
  <div class="measure" bind:this={mirror} aria-hidden="true"><span bind:this={marker}></span></div>
</div>

<style>
  .editor-body { min-height: 0; flex: 1; position: relative; }
  textarea, .measure {
    box-sizing: border-box;
    font: var(--editor-font-size) / var(--editor-leading) var(--editor-font-family);
    overflow-wrap: break-word;
    white-space: pre-wrap;
    tab-size: 4;
    padding: var(--writing-padding-top, 0) 12px var(--writing-padding-bottom, 32px) 2px;
    border: 0;
    margin: 0;
  }
  textarea {
    width: 100%;
    height: 100%;
    display: block;
    color: var(--ink);
    caret-color: var(--accent);
    background: transparent;
    border-radius: 0;
    resize: none;
  }
  textarea:focus-visible { outline: 0; }
  .typing-guide textarea:focus-visible { box-shadow: calc(-1 * var(--typing-guide)) 0 var(--line-strong); }
  textarea::placeholder { color: var(--placeholder); }
  .measure { position: absolute; inset: 0 auto auto 0; visibility: hidden; pointer-events: none; }
  .measure span { display: inline-block; vertical-align: top; height: 1px; width: 0; }
  @media (forced-colors: active) { textarea:focus-visible { outline: 1px solid Highlight; outline-offset: -1px; } }
</style>
