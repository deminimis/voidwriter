import type { Cursor, WritingView } from './desktop';

export type Band = { top: number; bottom: number };
export function sameCursor(a: Cursor, b: Cursor) {
  return a.start === b.start && a.end === b.end && (a.scrollTop ?? null) === (b.scrollTop ?? null)
    && a.formatted?.start === b.formatted?.start && a.formatted?.end === b.formatted?.end
    && a.formatted?.scrollTop === b.formatted?.scrollTop;
}

export function scrollPadding(element: HTMLElement, view: WritingView, line: number) {
  if (!view.typewriter) return { top: 0, bottom: 32 };
  const fraction = view.typewriterUpper ? 1 / 3 : 1 / 2;
  return {
    top: Math.max(0, element.clientHeight * fraction - line / 2),
    bottom: Math.max(32, element.clientHeight * (1 - fraction) - line / 2),
  };
}

export function alignWritingLine(element: HTMLElement, view: WritingView, caret: Band, line: number) {
  const target = element.clientHeight * (view.typewriterUpper ? 1 / 3 : 1 / 2) - line / 2;
  element.scrollTop += caret.top - target;
}

export function paintWritingWindow(element: HTMLElement, view: WritingView, caret: Band, paragraph: Band, line: number) {
  if (view.contextMode === 'show' || (!view.paragraphFocus && !view.focusLines)) {
    element.removeAttribute('data-writing-window');
    return;
  }
  const before = Math.floor((view.focusLines - 1) / 2);
  const after = view.focusLines - 1 - before;
  const band = view.paragraphFocus ? paragraph : { top: caret.top - before * line, bottom: caret.top + (after + 1) * line };
  if (band.bottom <= 0 || band.top >= element.clientHeight) {
    element.removeAttribute('data-writing-window');
    return;
  }
  element.style.setProperty('--writing-start', `${Math.max(0, band.top)}px`);
  element.style.setProperty('--writing-end', `${Math.min(element.clientHeight, band.bottom)}px`);
  element.dataset.writingWindow = view.contextMode;
}
