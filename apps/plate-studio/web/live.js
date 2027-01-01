// What is changed elsewhere, by an agent or in another window, heard as it happens. It asks only
// while the page is in sight: a browser keeps few connections to one address, and tabs left open
// behind would hold them all. A page that comes back hears what it missed.

import { api } from './api.js';

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/**
 * Tells of `news`, with the changes in order, of `lost`, where some may have been missed and what
 * is shown has to be read again, and of `state`, when the line comes up or goes down.
 */
export class Live extends EventTarget {
  mark = 'now';
  up = null;

  constructor() {
    super();
    document.addEventListener('visibilitychange', () => this.turn());
    addEventListener('pagehide', () => this.asking?.abort());
    addEventListener('pageshow', () => this.turn());
    this.turn();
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
        const news = await api.changes(this.mark, mine.signal);
        if (mine.signal.aborted) return;
        pause = 500;
        this.mark = news.mark;
        this.say(true);
        if (news.lost) this.dispatchEvent(new Event('lost'));
        if (news.changes.length) this.dispatchEvent(new CustomEvent('news', { detail: news.changes }));
      } catch (e) {
        if (e.name === 'AbortError') return;
        this.say(false);
        await wait(pause);
        pause = Math.min(8000, pause * 2);
      }
    }
  }
}
