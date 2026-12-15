// Preserve column offsets while hiding URLs, link targets and inline code.
const mask = (match) => 'x'.repeat(match.length);
const abbreviation =
  /(?:\b(?:e\.g|i\.e|etc|vs|cf|al|approx|incl|No|no|St|Dr|Mr|Ms|Mrs|Fig|fig|Sec|sec|p|pp|ch|vol)|\b[A-Z]|\.\.)$/;

export function formatMarkdown(text, lines) {
  let fence;
  return text
    .split('\n')
    .map((line, index) => {
      const open = line.match(/^\s*(```|~~~)/);
      if (open) {
        fence = fence === open[1] ? null : (fence ?? open[1]);
        return line;
      }
      if ((lines && !lines.has(index + 1)) || fence || /^\s*(\||#|<|>\s*$)/.test(line)) return line;
      const prefix = line.match(/^(?:> ?)*\s*(?:(?:[-*+]|\d+[.)])\s+)*/)[0];
      const indent = prefix.replace(/[^>]/g, ' ');
      const plain = line.slice(prefix.length).replace(/`[^`]*`|\]\([^)]*\)|https?:\/\/\S+/g, mask);
      const parts = [];
      let start = 0;
      for (const match of plain.matchAll(/([.!?])["')\]*_]*(\s+)(?=["'([*_]*[A-Z0-9])/g)) {
        if (match[1] === '.' && abbreviation.test(plain.slice(0, match.index))) continue;
        const end = prefix.length + match.index + match[0].length;
        parts.push(line.slice(start, end - match[2].length));
        start = end;
      }
      parts.push(line.slice(start));
      return parts.join('\n' + indent);
    })
    .join('\n');
}
