// Shows the memory at the pointer, or at the point picked with the arrow keys.
const chart = document.getElementById("chart"), at = document.getElementById("at"), plot = at.parentNode;
const points = JSON.parse(chart.dataset.points), top_ = +chart.dataset.top, end = points[points.length - 1].h;
let i = points.length - 1;
function show(n) {
  i = Math.max(0, Math.min(points.length - 1, n));
  const { h, mb } = points[i], x = h / end * 100, minutes = Math.round(h * 60);
  at.hidden = false;
  at.style.left = x + "%";
  at.classList.toggle("left", x > 60);
  at.firstChild.style.top = 100 - mb / top_ * 100 + "%";
  at.lastChild.textContent = `${mb.toFixed(1)} MB after ${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}
plot.addEventListener("pointermove", e => {
  const box = plot.getBoundingClientRect(), h = (e.clientX - box.left) / box.width * end;
  show(points.reduce((best, p, n) => Math.abs(p.h - h) < Math.abs(points[best].h - h) ? n : best, 0));
});
plot.addEventListener("pointerleave", () => at.hidden = true);
chart.addEventListener("blur", () => at.hidden = true);
chart.addEventListener("keydown", e => {
  const to = { ArrowLeft: i - 1, ArrowRight: i + 1, Home: 0, End: points.length - 1 }[e.key];
  if (to === undefined) return;
  e.preventDefault();
  show(to);
});
