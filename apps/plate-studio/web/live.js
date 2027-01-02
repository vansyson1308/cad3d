// What is changed elsewhere, by an agent or in another window, heard as it happens. It asks only
// while the page is in sight: a browser keeps few connections to one address, and tabs left open
// behind would hold them all. A page that comes back hears what it missed.

import { api } from './api.js';
import { line } from './line.js';

/**
 * Tells of `news`, with the changes in order, of `lost`, where some may have been missed and what
 * is shown has to be read again, and of `state`, when the line comes up or goes down.
 */
export class Live extends EventTarget {
  mark = 'now';
  up = null;
  ended = new AbortController();

  constructor() {
    super();
    const { signal } = this.ended;
    document.addEventListener('visibilitychange', () => this.turn(), { signal });
    addEventListener('pagehide', () => this.asking?.abort(), { signal });
    addEventListener('pageshow', () => this.turn(), { signal });
    this.turn();
  }

  /** Asks no more. */
  stop() {
    this.ended.abort();
    this.asking?.abort();
  }

  turn() {
    if (document.visibilityState === 'hidden') this.asking?.abort();
    else if (!this.asking || this.asking.signal.aborted) this.run();
  }

  say(up) {
    if (this.up === up) return;
    this.up = up;
    this.dispatchEvent(new Event('state'));
  }

  async run() {
    const mine = new AbortController();
    this.asking = mine;
    for (let pause = 500; !mine.signal.aborted; ) {
      try {
        // After a silence, or where another run answers, all is read again before anything else.
        if (line.held && !(await line.check())) throw new Error(line.why);
        const news = await api.changes(this.mark, mine.signal);
        if (mine.signal.aborted) return;
        if (!(await line.reached(news.mark))) throw new Error(line.why);
        if (mine.signal.aborted) return;
        pause = 500;
        this.mark = news.mark;
        this.say(true);
        if (news.lost) this.dispatchEvent(new Event('lost'));
        if (news.changes.length) this.dispatchEvent(new CustomEvent('news', { detail: news.changes }));
      } catch (e) {
        if (e.name === 'AbortError') return;
        if (e.code === 'offline') await line.fell();
        this.say(false);
        await line.pause(pause);
        pause = Math.min(8000, pause * 2);
      }
    }
  }
}
