// The first script of every page, and one of its own: the page is some twenty files, each on a line
// of its own, and where the line of one script or style breaks, a browser gives the page up without
// a word. Then the page is opened anew, twice at most within a minute, and after that it says what
// is the matter. Nothing is typed yet when the files come in, so nothing is lost by it.

(() => {
  const KEY = `plate-studio:start:${location.pathname}`;
  const TIMES = 2;
  const WITHIN = 60_000;

  /** Whether the page may be opened anew once more; it is counted where it may. */
  function once() {
    try {
      const before = JSON.parse(sessionStorage.getItem(KEY) ?? '[]').filter((t) => Date.now() - t < WITHIN);
      if (before.length >= TIMES) return false;
      sessionStorage.setItem(KEY, JSON.stringify([...before, Date.now()]));
      return true;
    } catch {
      // Without a place to count, it would go on for ever.
      return false;
    }
  }

  function say() {
    const lead = document.createElement('p');
    lead.className = 'lead';
    lead.textContent = 'Chưa tải đủ trang từ Plate Studio trên máy này. Kiểm tra cửa sổ chương trình còn mở không.';
    const again = document.createElement('button');
    again.type = 'button';
    again.className = 'primary';
    again.textContent = 'Thử lại';
    again.addEventListener('click', () => {
      try {
        sessionStorage.removeItem(KEY);
      } catch {
        // It was not counted either.
      }
      location.reload();
    });
    const box = document.createElement('section');
    box.className = 'headline is-bad';
    box.append(lead, again);
    (document.getElementById('results') ?? document.getElementById('state')).replaceChildren(box);
    const name = document.getElementById('project-name');
    if (name) name.textContent = 'Chưa mở được';
  }

  let given = false;
  const broken = (e) => {
    const part = e.target;
    const needed = part instanceof HTMLScriptElement || (part instanceof HTMLLinkElement && part.rel === 'stylesheet');
    if (!needed || given) return;
    given = true;
    if (once()) setTimeout(() => location.reload(), 200);
    else if (document.readyState === 'loading') addEventListener('DOMContentLoaded', say);
    else say();
  };
  // A file that did not come tells its own element only, so it is heard on the way down.
  addEventListener('error', broken, true);
})();
