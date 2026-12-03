export interface Heading {
  text: string;
  level: number;
  offset: number;
}

export function markdownHeadings(text: string): Heading[] {
  const lines = text.split('\n');
  const frontMatterEnd = lines[0]?.trim() === '---' ? lines.findIndex((line, index) => index > 0 && /^(---|\.\.\.)\s*$/.test(line)) : -1;
  const headings: Heading[] = [];
  let offset = 0;
  let fence: string | undefined;
  let previous: { text: string; offset: number } | undefined;
  for (const [index, raw] of lines.entries()) {
    const start = offset;
    offset += raw.length + 1;
    if (index <= frontMatterEnd) continue;
    const line = raw.trimEnd();
    const marker = /^ {0,3}(\x60{3,}|~{3,})(.*)$/.exec(line);
    if (marker) {
      if (!fence) fence = marker[1];
      else if (marker[1][0] === fence[0] && marker[1].length >= fence.length && !marker[2].trim()) fence = undefined;
      previous = undefined;
      continue;
    }
    if (fence) continue;

    const heading = /^ {0,3}(#{1,6})[ \t]+(.+)$/.exec(line);
    if (heading) {
      const label = heading[2].replace(/[ \t]+#+[ \t]*$/, '').trim();
      if (label) headings.push({ text: label, level: heading[1].length, offset: start });
      previous = undefined;
    } else if (previous && /^ {0,3}(=+|-+)$/.test(line)) {
      headings.push({ ...previous, level: line.includes('=') ? 1 : 2 });
      previous = undefined;
    } else {
      previous = /^ {0,3}[^ \t#>]/.test(line) && !/^ {0,3}(?:[-+*]\s|\d+[.)]\s|[-*_=]{2,}$)/.test(line)
        ? { text: line.trim(), offset: start }
        : undefined;
    }
  }
  return headings;
}
