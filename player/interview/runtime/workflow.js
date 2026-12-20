const jobStates = ['running', 'ready', 'review', 'accepted', 'cancelled', 'blocked'];
const taskStates = ['pending', 'running', 'verified', 'waiting', 'failed', 'cancelled'];
export const roles = { gameplay: 'Gameplay', models: '3D Models', vfx: 'VFX' };

function records(items, valid) {
  if (!Array.isArray(items)) return false;
  const ids = new Set();
  for (const item of items) {
    if (typeof item?.id !== 'string' || !item.id.trim() || ids.has(item.id) || !valid(item))
      return false;
    ids.add(item.id);
  }
  return true;
}
function task(item) {
  return (
    typeof item.role === 'string' &&
    Object.hasOwn(roles, item.role) &&
    taskStates.includes(item.state) &&
    (item.location === undefined ||
      (Array.isArray(item.location) &&
        item.location.length === 3 &&
        item.location.every((value) => Number.isFinite(value) && Math.abs(value) <= 1000000))) &&
    (item.requests === undefined ||
      (item.state === 'waiting' &&
        Array.isArray(item.requests) &&
        item.requests.length > 0 &&
        item.requests.length <= 8 &&
        item.requests.every(
          (line) => typeof line === 'string' && !!line.trim() && line.length <= 500,
        ))) &&
    typeof item.goal === 'string' &&
    !!item.goal.trim() &&
    item.goal.length <= 2000 &&
    Number.isSafeInteger(item.attempt) &&
    item.attempt >= 0
  );
}

export async function workflow(data, signal) {
  const response = await fetch('/api/turn', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-Banana-Workflow': '1' },
    body: JSON.stringify(data),
    redirect: 'error',
    signal,
  });
  if (response.status === 503) return null;
  if (!response.ok) throw Error('Workflow unavailable');
  const body = await response.json();
  if (!records(body?.jobs, (job) => jobStates.includes(job.state) && records(job.tasks, task)))
    throw Error('Invalid workflow response');
  return body.jobs;
}
