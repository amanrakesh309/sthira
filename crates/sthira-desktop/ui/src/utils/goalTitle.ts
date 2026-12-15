// A display excerpt only. Saved instructions are never changed.
export function goalTitle(goal: string): string {
  const text = goal.trim().split(/\r?\n/, 1)[0].replace(/\s+/g, ' ').trim();
  const letters = Array.from(text);
  if (letters.length <= 80) return text;
  const excerpt = letters.slice(0, 79).join('');
  const boundary = excerpt.lastIndexOf(' ');
  return `${(boundary > 48 ? excerpt.slice(0, boundary) : excerpt).trimEnd()}…`;
}
