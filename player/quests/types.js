// A persisted board has no live jobs. The editor and planner share this decoder.
const text = (value) => typeof value === 'string';
const rank = (value) => Number.isInteger(value) && value >= 0 && value < 4;
function ticket(row) {
  return (
    row &&
    text(row.id) &&
    row.id.length > 0 &&
    text(row.title) &&
    text(row.description) &&
    text(row.owner) &&
    text(row.tag) &&
    text(row.kind) &&
    rank(row.status) &&
    rank(row.priority) &&
    (row.example === undefined || typeof row.example === 'boolean') &&
    row.jobId === undefined &&
    Array.isArray(row.comments) &&
    row.comments.every(text) &&
    Array.isArray(row.checks) &&
    row.checks.every((c) => text(c?.text) && typeof c.done === 'boolean')
  );
}

export function board(value) {
  if (
    !Number.isSafeInteger(value?.next) ||
    value.next < 1 ||
    typeof value.showExamples !== 'boolean' ||
    !Array.isArray(value.tickets) ||
    !value.tickets.every(ticket) ||
    new Set(value.tickets.map((t) => t.id)).size !== value.tickets.length
  )
    throw Error('Invalid quest board');
  // Boards saved before direct builds can carry retired demo assignments.
  for (const row of value.tickets) {
    if (row.owner !== 'You') row.owner = 'Unassigned';
  }
  return value;
}
