const balance =
  /\b(?:(?:start|begin)s? with|starting (?:balance|with)|(?:empieza|comienza|arranca)[ns]? con|saldo inicial)\b/i;
const sale = /\b(?:sells?|selling|sold|sales?|vend(?:e[ns]?|er|o|id[ao])|ventas?)\b/i;
const purchase = /\b(?:spends?|buys?|costs?|pays?|gasta[ns]?|compra[ns]?|cuesta[ns]?|paga[ns]?)\b/i;
const first = /\b(?:first|primer[oa]?)\b/i;

function label(text) {
  if (balance.test(text) && money(text)?.currency) return 'Starting balance';
  if (purchase.test(text) && first.test(text)) return 'First purchase';
  if (sale.test(text) || /\b(?:earns?|rewards?|gana[ns]?|recompensas?)\b/i.test(text))
    return 'Rewards';
  if (/\b(?:solos?|solitario|co-op|multiplayer|multijugador)\b/i.test(text)) return 'Players';
  if (/\b(?:wins?|goal|finish line|meta|objetivo)\b/i.test(text)) return 'Goal';
  return 'Gameplay';
}

const boundary =
  /(?<=[.!?;])\s+|[\r\n]+|(?:,\s*(?:(?:and|y|then|luego)\s+)?|\s+(?:and|y|where|donde|then|luego)\s+)/gi;
const clause =
  /^(?:(?:they|players|you|los jugadores)\s+)?(?:starts?|begins?|sells?|spends?|buys?|pays?|each|(?:(?:the|their|your) )?first|(?:empieza|comienza|arranca|vende|gasta|compra|paga)[ns]?|cada|(?:(?:el|la|su|tu) )?primer[oa]?|\d+ \w+ (?:per|por))\b/i;
const action =
  /^(?:(?:they|players|you|los jugadores)\s+)?(?:(?:race|collect|battle|fight|drive|win|dodge)s?|(?:corre|recoge|lucha|esquiva|gana)[ns]?)\b/i;

function decisions(brief) {
  const rows = [];
  if (typeof brief !== 'string' || brief.length > 2000) return rows;
  let start = 0;
  function add(end) {
    const text = brief.slice(start, end).trim();
    if (text)
      rows.push({
        id: String(rows.length),
        label: label(text),
        text,
        start: brief.indexOf(text, start),
      });
  }
  for (const match of brief.matchAll(boundary)) {
    const next = match.index + match[0].length;
    if (match[0].trim()) {
      const following = brief.slice(next);
      if (!clause.test(following) && !action.test(following)) continue;
      const previous = brief.slice(start, match.index).trim();
      if (!action.test(previous) && label(previous) === 'Gameplay') continue;
      if (/^(?:when|if|unless|cuando|si)\b/i.test(previous)) continue;
    }
    add(match.index);
    start = next;
  }
  add(brief.length);
  return rows;
}

const words = new Map();
for (const list of [
  'zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty',
  'cero uno dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince dieciséis diecisiete dieciocho diecinueve veinte',
])
  for (const [value, word] of list.split(' ').entries()) words.set(word, value);
words.set('una', 1);
words.set('un', 1);

const units = '(?:coin|gem|token|credit|moneda|gema|ficha|crédito)s?';
const number = String.raw`(?:\d+(?:[.,]\d+)?|${[...words.keys()].join('|')})`;
const standalone = new RegExp(String.raw`^[+−.,-]?${number}\b(?:.*\s${units})?$`, 'iu');
const amount = new RegExp(String.raw`\b(${number})(?:\s+(${units}))?\b`, 'giu');

function money(text) {
  const matches = [...text.matchAll(amount)].filter(
    ([, number, unit]) => unit || !/^una?$/i.test(number),
  );
  if (matches.length !== 1) return null;
  const [{ 0: raw, 1: number, 2: unit, index }] = matches;
  const value = words.get(number.toLowerCase()) ?? Number(number);
  if (!Number.isSafeInteger(value) || /[+−.,-]$/.test(text.slice(0, index))) return null;
  const currency = unit?.toLowerCase().replace(/s$/, '');
  return { raw, index, value, currency };
}

function term(rows, name) {
  const parts = rows.filter((item) => item.label === name);
  if (parts.length !== 1) return null;
  const [{ text }] = parts;
  const price = money(text);
  if (!price || /\b(?:not|never|no|if|might|maybe|unless|only|or|quizás|si|solo|o)\b/i.test(text))
    return null;
  const rule = text
    .replace(price.raw, '#')
    .replace(/[.;!]$/, '')
    .replace(/\s+/g, ' ');
  return { ...price, rule };
}

function perItem(rule) {
  return (
    sale.test(rule) &&
    (/^(?:each|every|cada) .+ (?:for|at|por|a|pays?|gives?|da) #$/i.test(rule) ||
      /^(?:(?:they|players|you|los jugadores) )?(?:sells?|vende[ns]?) (?:each|every|cada) .+ (?:for|at|por|a) #$/i.test(
        rule,
      ) ||
      /\b(?:for|at|por|a) # (?:each|cada un[oa])$/i.test(rule) ||
      /^# (?:per|por) .+ (?:sold|vendid[ao])$/i.test(rule))
  );
}

function progression(rows) {
  const start = term(rows, 'Starting balance');
  const reward = term(rows, 'Rewards');
  const cost = term(rows, 'First purchase');
  if (
    !start?.currency ||
    !reward?.value ||
    !cost ||
    start.currency !== reward.currency ||
    (cost.currency && cost.currency !== start.currency) ||
    !/\b(?:with|con|balance|inicial)[: ]+#$/i.test(start.rule) ||
    !perItem(reward.rule) ||
    !/(?:costs?|cuestan?|for|por) #$|(?:spends?|pays?|gasta[ns]?|paga[ns]?) # (?:on|for|en|por) /i.test(
      cost.rule,
    )
  )
    return null;
  const count = Math.max(0, Math.ceil((cost.value - start.value) / reward.value));
  const unit = /\b(?:vend|venta)/i.test(reward.rule) ? 'venta' : 'sale';
  return `${count} ${unit}${count === 1 ? '' : 's'}`;
}

export function sections(brief) {
  const rows = decisions(brief);
  return {
    rows: rows.map(({ id, label, text }) => ({ id, label, text })),
    progression: progression(rows),
  };
}

const command = /^(?:make (?:that|it)|(?:change|set) (?:that|it) to|que sea[n]?|c[áa]mbialo a)\s+/i;
const invalid = { error: 'That amount is unclear.' };
const unchanged = { error: 'No change.' };

export function revise(brief, id, input) {
  const row = decisions(brief).find((item) => item.id === id);
  if (!row) return { error: 'Section unavailable.' };
  if (typeof input !== 'string' || !input.trim()) return unchanged;
  if (input.length > 2000) return { error: 'Plan exceeds 2,000 characters.' };
  let text = input.trim();
  const request = text.replace(command, '').replace(/[.!]$/, '');
  const next = money(request);
  if (command.test(text) || standalone.test(request)) {
    const old = money(row.text);
    if (!old?.currency || next?.raw !== request || next.currency !== old.currency) return invalid;
    if (next.value === old.value) return unchanged;
    text = row.text.slice(0, old.index) + request + row.text.slice(old.index + old.raw.length);
  } else if (!/[.!?;]$/.test(text)) {
    text += row.text.match(/[.!?;]$/)?.[0] ?? '';
  } else if (!/[.!?;]$/.test(row.text) && brief.slice(row.start + row.text.length).trim()) {
    text = text.replace(/[.]$/, '');
  }
  if (text === row.text) return unchanged;
  const result = brief.slice(0, row.start) + text + brief.slice(row.start + row.text.length);
  if (result.length > 2000) return { error: 'Plan exceeds 2,000 characters.' };
  return { brief: result, text };
}
