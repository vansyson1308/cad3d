// What is asked of a model's motion. None of it writes: a pose is worked out for the angle that is
// named, and a scan is kept beside the project, not in it. This is the one place of the page that
// knows these addresses.

import { json } from './api.js';

const motion = (id) => `/api/models/${encodeURIComponent(id)}/motion`;
const scan = (id, sid) => `${motion(id)}/scan/${encodeURIComponent(sid)}`;

/**
 * Where everything stands: `body` names the content by `version` and `contentHash`, with `proposal`
 * or `revision` where it is not the draft, and asks for `angles` or a `range`.
 */
export const solve = (id, body, signal) => json('POST', `${motion(id)}/solve`, body, { signal, twice: true });

/**
 * Where the tool of the content that `body` names goes, held against its target: with `drawn` both
 * ways whole. The content is named as for `solve`.
 */
export const way = (id, body, signal) => json('POST', `/api/models/${encodeURIComponent(id)}/path`, body, { signal, twice: true });

export const scans = {
  /** Begins to try the whole way of `body`'s content, or gives the scan that there is of it. */
  start: (id, body, signal) => json('POST', `${motion(id)}/scan`, body, { signal, passing: true }),
  /** The scan `sid`, once it is over or `seconds` have passed. */
  wait: (id, sid, seconds, signal) => json('POST', scan(id, sid), { seconds }, { signal, twice: true }),
  cancel: (id, sid) => json('POST', `${scan(id, sid)}/cancel`, {}, { passing: true }),
};
