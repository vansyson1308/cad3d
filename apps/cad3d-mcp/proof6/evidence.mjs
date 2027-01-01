// Whether a picture that was kept still speaks of what is open now. A picture is kept with what it was made
// of: the session of the workbench (`workbench.run` of `cad_capabilities`, drawn anew at each opening), the project, its content, the trace by its digest and the sample. It is
// held against a fresh reading of the same five, and never against another picture.

/** Why `kept` is no evidence for `now`, or null where it is. The first reason is told, in a fixed order. */
export function stale(kept, now) {
  const fields = ['session', 'project', 'contentHash', 'traceSha256', 'sample'];
  for (const side of [kept, now]) if (fields.some((k) => side?.[k] === undefined || side[k] === null || side[k] === '')) return 'NOT_WHOLE';
  if (kept.session !== now.session) return 'OTHER_SESSION';
  if (kept.project !== now.project) return 'OTHER_PROJECT';
  if (kept.contentHash !== now.contentHash) return 'OLD_CONTENT';
  if (kept.traceSha256 !== now.traceSha256) return 'OTHER_TRACE';
  if (kept.sample !== now.sample) return 'OTHER_SAMPLE';
  return null;
}
