// The private loader emits one marker per failed coalesced job. Never copy
// free-form URLs, remote diagnostics or scene paths into the report.
export function collectFailures(jobs, host, frame, expected) {
  for (const line of host) {
    if (!line.startsWith('[lab-job] ')) continue;
    const match =
      /^\[lab-job\] ([a-f0-9]{64}) (Bytes|Mesh|Image|Texture\(\d+\)|Audio|Model) (resolve|decode) (not-found|forbidden|unsupported|offline|network|invalid|unknown-version) (true|false)$/.exec(
        line,
      );
    if (!match) throw Error('invalid failure marker');
    const [, key, want, stage, kind, miss] = match;
    jobs.push({ frame, key, want, stage, kind, replayMiss: miss === 'true' });
  }
  if (jobs.length !== expected)
    throw Error('failure trace disagrees with loader at frame ' + frame);
}
