// The way in of version 3, for a companion as well: its bare name is started as it is, so that the system
// finds it, and it is told of another folder for the data as a script of the plugin is.

import { Front as Front3, givenBy, storeIn } from '../review/front.mjs';

export { givenBy, storeIn };

export class Front extends Front3 {
  static open(setup, name, options) {
    return super.open({ ...setup, launches: setup.launches.map((l) => (l.form === 'companion' ? { ...l, launcher: 'package-node' } : l)) }, name, options);
  }
}

/** A tool's answer as the whole message a host gets, a refusal of the protocol included. */
export const message = (wire, name, args = {}) => wire.ask('tools/call', { name, arguments: args }).then((result) => ({ result }), (e) => {
  if (!e.protocol) throw e;
  return { error: { code: e.code, message: e.message } };
});
/** What stands in the answer, wherever it stands. */
export const inside = (m) => m.result?.structuredContent ?? JSON.parse(m.result.content.find((x) => x.type === 'text').text);
