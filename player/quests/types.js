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
    rank(row.status) &&
    rank(row.priority) &&
    row.jobId === undefined &&
    Array.isArray(row.comments) &&
    row.comments.every(text) &&
    Array.isArray(row.checks) &&
    row.checks.every((c) => text(c?.text) && typeof c.done === 'boolean')
  );
}
const authored = (row) => !row.example || row.owner === 'You' || row.comments.length > 0;

export function board(value) {
  if (
    !Number.isSafeInteger(value?.next) ||
    value.next < 1 ||
    !Array.isArray(value.tickets) ||
    !value.tickets.every(ticket) ||
    new Set(value.tickets.map((t) => t.id)).size !== value.tickets.length
  )
    throw Error('Invalid quest board');
  return {
    next: value.next,
    tickets: value.tickets.filter(authored).map(({ kind, example, ...row }) => ({
      ...row,
      owner: row.owner === 'You' ? 'You' : 'Unassigned',
    })),
  };
}
