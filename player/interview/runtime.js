const storageKey = 'banana.game-brief.v1';
export const asSketch = (brief) => ({ brief, move: 'sketch', reply: '' });

export function saved() {
  try {
    const brief = sessionStorage.getItem(storageKey);
    if (brief?.trim() && brief.length <= 2000) return asSketch(brief);
  } catch {
    // Private browsing can disable session storage.
  }
  return null;
}

const draftKey = 'banana.draft.v1';
// Roblox opens in this tab, so what was being sent waits here for the way back.
export function signIn(draft) {
  try {
    sessionStorage.setItem(draftKey, draft);
  } catch {}
  location.assign('/auth/roblox/start');
}
export function takeDraft() {
  try {
    const draft = sessionStorage.getItem(draftKey);
    sessionStorage.removeItem(draftKey);
    return draft || '';
  } catch {
    return '';
  }
}

export async function request(data, signal) {
  const response = await fetch('/api/turn', {
    method: 'POST',
    redirect: 'error',
    signal,
    headers: { 'Content-Type': 'application/json', 'X-Banana-Interview': '1' },
    body: JSON.stringify(data),
  });
  if (data.action === 'open' && response.status === 503) return { live: false };
  if (response.status === 401) throw Error('signed out');
  if (response.status === 429) {
    const body = await response.json();
    if (typeof body?.busy !== 'boolean') throw Error('Invalid status');
    throw Error(body.busy ? 'busy' : 'limit');
  }
  if (!response.ok) throw Error('Interview unavailable');
  return response.json();
}

export function validCard(card) {
  return (
    !!card &&
    (card.example === undefined ||
      card.example === '' ||
      (card.move === 'ask' &&
        typeof card.example === 'string' &&
        !!card.example.trim() &&
        card.example.length <= 160)) &&
    (card.description === undefined ||
      (card.move === 'ask'
        ? typeof card.description === 'string' &&
          !!card.description.trim() &&
          card.description.length <= 240
        : card.description === '')) &&
    typeof card.brief === 'string' &&
    card.brief.length <= 2000 &&
    typeof card.reply === 'string' &&
    card.reply.length <= 1200 &&
    (['ask', 'suggest'].includes(card.move)
      ? !!card.reply.trim()
      : ['sketch', 'stop'].includes(card.move) &&
        !card.reply &&
        (card.move === 'stop' || !!card.brief.trim()))
  );
}

export function remember(card) {
  try {
    if (card?.brief.trim()) sessionStorage.setItem(storageKey, card.brief);
    else sessionStorage.removeItem(storageKey);
    return true;
  } catch {
    return false;
  }
}
