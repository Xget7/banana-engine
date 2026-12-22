export function post(data, signal) {
  return fetch('/api/turn', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-Banana-Workflow': '1' },
    body: JSON.stringify(data),
    redirect: 'error',
    signal,
  });
}

export async function command(data) {
  const response = await post(data);
  if (response.status === 401) throw Error('signed out');
  if (!response.ok) throw Error(response.status === 409 ? 'Out of date' : 'Workflow unavailable');
  return response.json();
}
