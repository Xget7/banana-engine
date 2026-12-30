export function received(work, id) {
  if (!work) return;
  const question = work.hud?.omnibox.pendingClarification;
  if (question?.id === id)
    return {
      kind: 'clarify',
      question: id,
      reply: question.question ?? 'Which one?',
      asker: question.askedBy,
    };
  const review = work.reviews.find((item) => item.job === id);
  if (review) return { kind: 'preview', build: { job: id, role: review.role } };
  if (work.units.some((unit) => unit.job === id)) return { note: 'Accepted' };
  if (work.stuck?.some((item) => item.job === id)) return { note: 'Stopped' };
}

const text = (value) => typeof value === 'string';
const optional = (value) => value == null || text(value);

function recover(turn) {
  if (!turn) return [];
  const { id, message, sentAt, target, images, failure, request } = turn;
  if (
    !text(id) ||
    !text(message) ||
    !text(failure) ||
    !optional(target) ||
    !Number.isSafeInteger(sentAt) ||
    !Number.isFinite(new Date(sentAt).getTime())
  )
    return [];
  const row = { id, message, sentAt, target, failure };
  if (!request) return [row];
  const { message: prompt, targets, previous, using, specialist } = request;
  if (
    !text(prompt) ||
    !text(previous?.id) ||
    !optional(previous.replyTo) ||
    !optional(using) ||
    !optional(specialist) ||
    !Array.isArray(targets) ||
    !targets.every((item) => text(item?.label) && optional(item.path) && optional(item.job)) ||
    (images !== undefined &&
      (!Array.isArray(images) ||
        !images.every(
          (image) =>
            text(image?.name) && text(image.url) && image.url.startsWith('data:image/jpeg;base64,'),
        )))
  )
    return [];
  return [{ ...row, images, request: { message: prompt, targets, previous, using, specialist } }];
}

export function savedRequests(key) {
  try {
    const saved = JSON.parse(sessionStorage.getItem(key));
    return Array.isArray(saved) ? saved.slice(-40).flatMap(recover) : [];
  } catch {
    return [];
  }
}

export function saveRequests(key, turns) {
  const saved = turns
    .filter((turn) => turn.request)
    .map(({ id, message, sentAt, target, images, request, failure }) => ({
      id,
      message,
      sentAt,
      target,
      images,
      request,
      failure: failure || 'Request interrupted',
    }));
  try {
    if (saved.length) sessionStorage.setItem(key, JSON.stringify(saved));
    else sessionStorage.removeItem(key);
  } catch {
    const compact = saved.map((turn) =>
      turn.images?.length
        ? {
            id: turn.id,
            message: turn.message,
            sentAt: turn.sentAt,
            failure: 'Attachments unavailable',
          }
        : turn,
    );
    try {
      sessionStorage.setItem(key, JSON.stringify(compact));
    } catch {}
  }
}
