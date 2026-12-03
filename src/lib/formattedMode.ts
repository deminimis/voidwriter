export function unsupportedMarkdown(text: string): string | undefined {
  if (text.length > 512 * 1024) return 'This draft is too large for formatted editing.';
  if (/^(?:---|\+\+\+)[ \t]*\r?\n/.test(text)) return 'This draft begins with a metadata block or a leading rule.';
  const extended = /(?:^ {0,3}\[\^.+?\]:|^\s*(?:[-+*]|\d+[.)])\s+\[[ xX]\]\s|^ {0,3}\|?(?:\s*:?-+:?\s*\|)+\s*:?-+:?\s*\|?\s*$|\[\[|\[\^|<\/?[a-zA-Z][^>\n]*>|<!--|\$\$|^ {0,3}:::)/;
  let fence: string | undefined;
  for (const line of text.split('\n')) {
    const opening = /^ {0,3}(\x60{3,}|~{3,})(.*)$/.exec(line);
    if (opening) {
      if (!fence) fence = opening[1];
      else if (fence[0] === opening[1][0] && opening[1].length >= fence.length && !opening[2].trim()) fence = undefined;
    } else if (!fence && extended.test(line)) {
      return 'This draft uses Markdown features that are safest to edit in source mode.';
    }
  }
  return undefined;
}
