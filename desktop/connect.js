const list = document.getElementById('list');
const input = document.getElementById('url');
let seen = false;
setTimeout(() => { if (!seen) empty('No pultd found. Is it running, on this network? Type its address below.'); }, 4000);

function empty(text) {
  const d = document.createElement('div');
  d.className = 'empty';
  d.textContent = text;
  list.replaceChildren(d);
}

window.pultDesktop.onFound(({ current, found }) => {
  if (!input.value && current) input.value = current;
  if (!found.length) { if (seen) empty('No pultd found.'); return; }
  seen = true;
  list.replaceChildren(...found.map((p) => {
    const b = document.createElement('button');
    b.className = 'row' + (p.url === current ? ' cur' : '');
    const t = document.createElement('div');
    const name = document.createElement('b');
    name.textContent = p.show ? `${p.show}` : p.name;
    const sub = document.createElement('span');
    sub.textContent = `${p.name} · ${p.url.replace(/^http:\/\/|\/$/g, '')}`;
    t.append(name, sub);
    b.append(t);
    if (p.url === current) { const tag = document.createElement('span'); tag.className = 'tag'; tag.textContent = 'Last used'; b.append(tag); }
    b.addEventListener('click', () => window.pultDesktop.connect(p.url));
    return b;
  }));
});

document.getElementById('f').addEventListener('submit', (e) => {
  e.preventDefault();
  if (input.value.trim()) window.pultDesktop.connect(input.value.trim());
});
