// A place, an inspection report and the add-on manifest belong to this request.
export function responses(res) {
  const send = (status, type, body) =>
    res.writeHead(status, { 'content-type': type, 'cache-control': 'no-store' }).end(body);
  return {
    json: (status, value) => send(status, 'application/json', JSON.stringify(value)),
    binary: (bytes) => send(200, 'application/octet-stream', bytes),
  };
}
