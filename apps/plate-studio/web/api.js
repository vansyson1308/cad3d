// The API, one function a route. An error the server explains carries its words; one without words
// means the server did not answer. What writes is neither sent while the line is down nor sent twice:
// see `line.js`.

import { line } from './line.js';

export class ApiError extends Error {
  constructor(status, code, message, more = {}) {
    super(message);
    this.status = status;
    this.code = code;
    this.more = more;
  }
}

/** The whole answer: one that breaks off half way is none. */
async function whole(path, how) {
  const r = await fetch(path, how);
  return new Response(await r.arrayBuffer(), r);
}

/** Asks once more where the line broke before the answer came, if asking twice does no harm. */
async function asked(path, how, twice) {
  try {
    return await whole(path, how);
  } catch (e) {
    if (e.name === 'AbortError' || !twice) throw e;
    await new Promise((r) => setTimeout(r, 200));
    return whole(path, how);
  }
}

/**
 * `twice` is for a request that changes nothing: a `GET`, unless said otherwise. Any other is a
 * write, and `passing` where it leaves nothing behind that anyone has to know of.
 */
async function send(method, path, body, { signal, keepalive, twice = method === 'GET', passing = false } = {}) {
  const writes = method !== 'GET' && !twice;
  if (writes && line.held) throw new ApiError(0, 'held', line.why);
  let response;
  try {
    const how = {
      method,
      signal,
      keepalive,
      headers: { ...(body !== undefined && { 'Content-Type': 'application/json' }), ...(writes && line.run && { 'X-Run': line.run }) },
      body: body === undefined ? undefined : typeof body === 'string' ? body : JSON.stringify(body),
    };
    response = await asked(path, how, twice);
  } catch (e) {
    if (e.name === 'AbortError') throw e;
    const lost = new ApiError(0, 'offline', 'Không liên lạc được với Plate Studio trên máy này. Kiểm tra cửa sổ chương trình còn mở không.');
    lost.unsure = writes && !passing;
    if (lost.unsure) line.broke();
    throw lost;
  }
  if (response.ok) return response;
  const text = await response.text();
  let error = {};
  try {
    error = JSON.parse(text).error ?? {};
  } catch {
    // Not the server's own answer; the status is all there is to say.
  }
  if (error.code === 'restarted') line.check();
  throw new ApiError(response.status, error.code ?? 'unknown', error.message ?? `Máy chủ trả lỗi ${response.status}.`, error);
}

export const json = async (...args) => (await send(...args)).json();

/** Downloads what a route answers, under the name the server gives it. */
async function file(path, body, how = { twice: true }) {
  const response = await send(body === undefined ? 'GET' : 'POST', path, body, how);
  const name = /filename="([^"]+)"/.exec(response.headers.get('Content-Disposition') ?? '')?.[1] ?? 'tep';
  return { blob: await response.blob(), name, headers: response.headers };
}

/** A package, with the `path` of the copy the program kept, or why it is `notKept`. */
async function dossier(path, body) {
  const f = await file(path, body, {});
  const said = (name) => decodeURIComponent(f.headers.get(name) ?? '');
  return { ...f, path: said('X-Package-File'), notKept: said('X-Package-Not-Kept'), sha256: said('X-Package-Sha256') };
}

line.ask = () => json('GET', '/api/meta');

const digit = (id) => `/api/digits/${encodeURIComponent(id)}`;
const dock = (id) => `/api/docks/${encodeURIComponent(id)}`;
const model = (id) => `/api/models/${encodeURIComponent(id)}`;
const project = (id) => `/api/projects/${encodeURIComponent(id)}`;

export const api = {
  meta: async () => line.heard(await json('GET', '/api/meta')),
  evaluate: (body, signal) => json('POST', '/api/evaluate', body, { signal, twice: true }),
  build: (body, signal) => json('POST', '/api/build', body, { signal, twice: true }),
  list: async () => (await json('GET', '/api/projects')).projects,
  create: (kind) => json('POST', '/api/projects', { kind, name: null }),
  import: (text) => json('POST', '/api/projects/import', text),
  open: (id) => json('GET', project(id)),
  /** A copy of the project, that goes on from `draft` where one is given. */
  duplicate: (id, draft) => json('POST', `${project(id)}/duplicate`, draft ? { draft } : {}),
  rename: (id, version, name) => json('PUT', `${project(id)}/name`, { version, name }),
  saveDraft: (id, body, keepalive) => json('PUT', `${project(id)}/draft`, body, { keepalive }),
  saveRevision: (id, body) => json('POST', `${project(id)}/revisions`, body),
  exportPackage: (id, body) => dossier(`${project(id)}/export`, body),
  /** Shows the folder packages are kept in, in the file manager of this machine. */
  openExports: () => json('POST', '/api/exports/open', {}, { passing: true }),
  report: (id, draft) => file(`${project(id)}/report`, { draft }),
  projectFile: (id, draft) => file(`${project(id)}/file`, { draft }),
  /** Links the project to the picture its figures are checked against, given in base64. */
  linkImage: (id, version, image) => json('PUT', `${project(id)}/source`, { version, image }),
  /** What the page of approval shows of the draft, or of a revision, and the ticket to approve it. */
  sheet: (id, revision) => json('POST', `${project(id)}/approval/sheet`, { revision }, { twice: true }),
  approve: (id, body) => json('POST', `${project(id)}/approval`, body),
  /** What came after `mark`: the answer waits until there is something. */
  changes: (mark, signal) => json('GET', `/api/changes/${encodeURIComponent(mark)}`, undefined, { signal, twice: false }),
};

/** LightDock projects, and the light traces kept beside them. */
export const docks = {
  limits: () => json('GET', '/api/docks/limits'),
  list: async () => (await json('GET', '/api/docks')).docks,
  create: (name, set = {}) => json('POST', '/api/docks', { name, set }),
  import: (text) => json('POST', '/api/docks/import', text),
  open: (id) => json('GET', dock(id)),
  rename: (id, version, name) => json('PUT', `${dock(id)}/name`, { version, name }),
  propose: (id, body, signal) => json('POST', `${dock(id)}/propose`, body, { signal, passing: true }),
  apply: (id, version, proposal) => json('POST', `${dock(id)}/apply`, { version, proposal }),
  step: (id, version, forward) => json('POST', `${dock(id)}/step`, { version, forward }),
  /** What is found of a draft, a revision or a proposal, and its meshes. */
  look: (id, body, signal) => json('POST', `${dock(id)}/look`, body, { signal, twice: true }),
  saveRevision: (id, body) => json('POST', `${dock(id)}/revisions`, body),
  exportPackage: (id, body) => dossier(`${dock(id)}/export`, body),
  projectFile: (id) => file(`${dock(id)}/file`),
};
export const traces = {
  list: async () => (await json('GET', '/api/traces')).traces,
  bringIn: (text) => json('POST', '/api/traces', { text }),
  compare: (before, after) => json('POST', '/api/traces/compare', { before, after }, { twice: true }),
};

/** MORPH ONE digits, and the segment traces kept beside them. */
export const digits = {
  limits: () => json('GET', '/api/digits/limits'),
  list: async () => (await json('GET', '/api/digits')).digits,
  create: (name, set = {}) => json('POST', '/api/digits', { name, set }),
  import: (text) => json('POST', '/api/digits/import', text),
  open: (id) => json('GET', digit(id)),
  rename: (id, version, name) => json('PUT', `${digit(id)}/name`, { version, name }),
  propose: (id, body, signal) => json('POST', `${digit(id)}/propose`, body, { signal, passing: true }),
  apply: (id, version, proposal) => json('POST', `${digit(id)}/apply`, { version, proposal }),
  step: (id, version, forward) => json('POST', `${digit(id)}/step`, { version, forward }),
  /** What is found of the draft, a revision or a proposal, and its meshes. */
  look: (id, body, signal) => json('POST', `${digit(id)}/look`, body, { signal, twice: true }),
  /** The bars at one sample of a trace, and what they run into there. */
  frame: (id, body, signal) => json('POST', `${digit(id)}/frame`, body, { signal, twice: true }),
  saveRevision: (id, body) => json('POST', `${digit(id)}/revisions`, body),
  compare: (id, body) => json('POST', `${digit(id)}/compare`, body, { twice: true }),
  exportPackage: (id, body) => dossier(`${digit(id)}/export`, body),
  projectFile: (id) => file(`${digit(id)}/file`),
};
/** Models declared as parameters, profiles and features. */
export const models = {
  limits: () => json('GET', '/api/models/limits'),
  list: async () => (await json('GET', '/api/models')).models,
  create: (name, whole) => json('POST', '/api/models', { name, model: whole }),
  import: (text) => json('POST', '/api/models/import', text),
  /** Has a mechanism looked for that takes a tool along a target: a new project, or a proposal for one. */
  synthesize: (body, signal) => json('POST', '/api/models/synthesize', body, { signal, passing: 'project' in body && !body.branch }),
  open: (id) => json('GET', model(id)),
  rename: (id, version, name) => json('PUT', `${model(id)}/name`, { version, name }),
  /** Puts `locks` in place of the places only the user changes. */
  locks: (id, version, locks) => json('PUT', `${model(id)}/locks`, { version, locks }),
  propose: (id, body, signal) => json('POST', `${model(id)}/propose`, body, { signal, passing: true }),
  apply: (id, version, proposal) => json('POST', `${model(id)}/apply`, { version, proposal }),
  step: (id, version, forward) => json('POST', `${model(id)}/step`, { version, forward }),
  /** What is found of the draft, a revision or a proposal, without its meshes and with them. */
  evaluate: (id, body, signal) => json('POST', `${model(id)}/evaluate`, body, { signal, twice: true }),
  look: (id, body, signal) => json('POST', `${model(id)}/look`, body, { signal, twice: true }),
  /** Pictures the kernel draws of it, cut open where asked. */
  preview: (id, body, signal) => json('POST', `${model(id)}/preview`, body, { signal, twice: true }),
  saveRevision: (id, body) => json('POST', `${model(id)}/revisions`, body),
  compare: (id, body) => json('POST', `${model(id)}/compare`, body, { twice: true }),
  exportPackage: (id, body) => dossier(`${model(id)}/export`, body),
  projectFile: (id) => file(`${model(id)}/file`),
  /** What a person is shown of the draft, or of a revision, and the ticket to say yes to it. */
  sheet: (id, revision) => json('POST', `${model(id)}/approval/sheet`, { revision }, { twice: true }),
  approve: (id, ticket) => json('POST', `${model(id)}/approval`, { ticket }),
};
export const segmentTraces = {
  list: async () => (await json('GET', '/api/segment-traces')).traces,
  bringIn: (text) => json('POST', '/api/segment-traces', { text }),
};
