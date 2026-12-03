// Packs the chapters into A4 pages so that no page is left mostly empty.
//
// Chrome moves a picture or box that does not fit to the next page and leaves the gap behind. This script
// builds the pages itself: it fills each one, shrinks a picture a little when that makes it fit, splits long
// tables and lists between rows, keeps a heading with what follows it, and lets a short chapter end share its
// page with the start of the next chapter.
window.addEventListener('load', () => {
  const MM = 96 / 25.4;
  const LIMIT = 256 * MM; // printable height of an A4 page with the margins in guide.css
  const MIN_SCALE = 0.62; // marked pictures: the markers stay in place down to this size
  const MIN_PLAIN_SCALE = 0.46;
  const chapters = [...document.querySelectorAll('section.chapter')];
  if (chapters.length === 0) return;

  const host = document.createElement('div');
  host.className = 'sheets';
  chapters[0].before(host);

  let sheet;
  const newSheet = () => {
    sheet = document.createElement('div');
    sheet.className = 'sheet';
    host.append(sheet);
  };
  const used = () => sheet.getBoundingClientRect().height;
  const fits = () => used() <= LIMIT;
  const isLead = (el) => el.matches('header.chapter-head, h3, h4, p.lede');

  const hasPicture = (el) => el.matches('figure.shot') || el.querySelector('figure.shot') !== null;
  // Narrows a picture block until it fits; returns false (and restores it) if it would get too small.
  const shrink = (el) => {
    if (!hasPicture(el)) return false;
    const floor = el.querySelector('.pin') ? MIN_SCALE : MIN_PLAIN_SCALE;
    for (let scale = 0.96; scale >= floor; scale -= 0.03) {
      el.style.width = `${scale * 100}%`;
      el.style.marginLeft = 'auto';
      el.style.marginRight = 'auto';
      if (fits()) return true;
    }
    el.style.width = el.style.marginLeft = el.style.marginRight = '';
    return false;
  };

  // Moves rows (or list items, or steps) over until the page is full; the rest stays in `el` for later.
  const split = (el) => {
    const table = el.matches('table.grid');
    if (!table && !el.matches('ol.steps, ol.legend, dl.glossary')) return false;
    const rows = table ? [...el.rows].slice(1) : [...el.children];
    const unit = el.matches('dl.glossary') ? 2 : el.matches('ol.legend.two') ? 2 : 1;
    if (rows.length < unit * 3) return false;
    const part = el.cloneNode(false);
    if (table) part.append(el.rows[0].cloneNode(true));
    sheet.append(part);
    const target = () => part;
    let moved = 0;
    while (moved + unit * 2 <= rows.length) {
      const group = rows.slice(moved, moved + unit);
      group.forEach((row) => target().append(row));
      if (!fits()) {
        group.forEach((row) => (table ? el.rows[0].parentNode : el).insertBefore(row, rows[moved + unit] ?? null));
        break;
      }
      moved += unit;
    }
    if (moved < unit * 2) {
      rows.slice(0, moved).reverse().forEach((row) => {
        const parent = table ? el.rows[0].parentNode : el;
        parent.insertBefore(row, table ? parent.rows[1] ?? null : parent.firstChild);
      });
      part.remove();
      return false;
    }
    // Numbering carries on in the second half.
    if (!table && (el.matches('ol.legend') || el.matches('ol.steps'))) {
      const counter = el.matches('ol.legend') ? 'legend' : 'step';
      const before = Number(el.dataset.start ?? 0) + moved;
      el.dataset.start = String(before);
      el.style.counterReset = `${counter} ${before}`;
    }
    return true;
  };

  newSheet();
  for (const chapter of chapters) {
    const blocks = [...chapter.children];
    const head = blocks[0];
    // A chapter starts on the current page only when a good part of it is still free.
    if (sheet.children.length > 0 && used() > LIMIT * 0.66) newSheet();
    else if (sheet.children.length > 0) head.classList.add('follows');
    head.id = chapter.id;

    const queue = [...blocks];
    while (queue.length > 0) {
      const block = queue.shift();
      sheet.append(block);
      if (fits()) continue;
      if (shrink(block)) continue;
      block.remove();
      if (split(block)) {
        newSheet();
        queue.unshift(block);
        continue;
      }
      // Headings must not be left alone at the foot of a page.
      const carried = [];
      while (sheet.lastElementChild && isLead(sheet.lastElementChild)) {
        carried.unshift(sheet.lastElementChild);
        sheet.lastElementChild.remove();
      }
      if (sheet.children.length === 0) {
        carried.forEach((el) => sheet.append(el));
        sheet.append(block);
        shrink(block);
        continue;
      }
      newSheet();
      carried.forEach((el) => {
        el.classList.remove('follows');
        sheet.append(el);
      });
      queue.unshift(block);
    }
    chapter.remove();
  }
});
