// What became of a call that was to make a project and was never answered: whether the project is there, and
// which one it is. It is told from two lists of `cad_list_projects`, one from before the call was sent and one
// from after, and from what each new project holds.
//
// It says which project it is only where there is no other reading: one new project of that name and kind,
// with the very content of the call, as it was made and in the name of the client that sent it. Everything else
// is `UNDETERMINED`, with all that could be meant, for a person to choose from. It never calls again and never
// takes anything away: it has no way to either, for it is given only lists.
//
// What it cannot tell apart: a second session of the same client that makes the same project under the same
// name while ours fails. Then there is one project, it holds what was asked for, and nothing is done twice.

export const IDENTIFIED = 'IDENTIFIED';
export const UNDETERMINED = 'UNDETERMINED';

/**
 * `sent` is `{ name, kind, client, contentHash }` of the call; what is not known there may be left out, and then
 * nothing can be identified. `before` and `after` are the `projects` of the two lists, `before` null where
 * nobody asked in time. `opened` has, for each candidate, `{ contentHash, version, by }` as `cad_open` gives it,
 * by the project's id.
 */
export function settle({ sent, before, after, opened }) {
  const had = new Set((before ?? []).map((p) => p.project));
  const same = (p) => p.name === sent.name && (!sent.kind || p.kind === sent.kind);
  const candidates = after.filter((p) => !had.has(p.project) && same(p)).map((p) => {
    const o = opened[p.project];
    return { project: p.project, version: o?.version ?? p.version ?? null, contentHash: o?.contentHash ?? null, by: o?.by ?? null };
  });
  const older = after.filter((p) => had.has(p.project) && same(p)).map((p) => p.project);
  const no = (why) => ({ state: UNDETERMINED, why, candidates, ...(older.length && { older }) });
  if (!before) return no('NO_LIST_BEFORE');
  if (!candidates.length) return no('NOTHING_NEW');
  if (candidates.length > 1) return no('SEVERAL_OF_THAT_NAME');
  const [one] = candidates;
  if (!sent.contentHash || !one.contentHash) return no('CONTENT_NOT_KNOWN');
  if (one.version !== 1) return no('CHANGED_SINCE');
  if (one.contentHash !== sent.contentHash) return no('OTHER_CONTENT');
  if (!sent.client || one.by !== sent.client) return no('MADE_BY_ANOTHER');
  return { state: IDENTIFIED, project: one.project, version: one.version, contentHash: one.contentHash, candidates };
}

/** What a hasty reader would take: the newest of that name. It is here to be shown wrong. */
export const newest = (name, after) => after.filter((p) => p.name === name).sort((a, b) => (a.savedAt < b.savedAt ? 1 : -1))[0]?.project ?? null;

/** The words for the person, which never say that nothing was written, and never offer to do it again unasked. */
export function said(r) {
  if (r.state === IDENTIFIED) return `Đã ghi: dự án ${r.project}, phiên bản ${r.version}, nội dung ${r.contentHash.slice(0, 8)}. Không cần gọi lại.`;
  const all = [...r.candidates.map((c) => c.project), ...(r.older ?? [])];
  return all.length
    ? `Chưa xác định: ${all.length} dự án mang tên đó (${all.join(', ')}). Mở ra xem rồi tự chọn. Chưa gọi lại và chưa xóa gì.`
    : 'Chưa xác định: danh sách chưa có dự án nào mang tên đó. Lệnh có thể chưa ghi hoặc còn đang chạy. Chưa gọi lại và chưa xóa gì.';
}
