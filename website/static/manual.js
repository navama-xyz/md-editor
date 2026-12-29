// The manual: the page list keeps its scroll position from page to page, and
// has a filter above it.
{
  const side = document.getElementById('side'), current = side.querySelector('[aria-current]');
  let saved = null;
  try { saved = sessionStorage.getItem('manual-list'); } catch {}
  if (saved !== null) side.scrollTop = Number(saved);
  if (current) {
    // Opened from a link elsewhere: the current page may be out of view.
    const box = side.getBoundingClientRect(), row = current.getBoundingClientRect();
    if (row.top < box.top - 1 || row.bottom > box.bottom + 1) side.scrollTop += row.top - box.top - (box.height - row.height) / 2;
  }
  addEventListener('pagehide', () => { try { sessionStorage.setItem('manual-list', side.scrollTop); } catch {} });

  const list = document.getElementById('list'), none = document.getElementById('none');
  document.getElementById('q').addEventListener('input', e => {
    const q = e.target.value.trim().toLowerCase();
    let title = null, any = false;
    for (const el of list.children) {
      if (el.tagName === 'B') { title = el; el.hidden = true; continue; }
      const show = el.textContent.toLowerCase().includes(q);
      el.hidden = !show;
      if (show) { any = true; if (title) title.hidden = false; }
    }
    none.hidden = any;
  });
}
