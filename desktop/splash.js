// The splash card: the engines on the network (pick one, then Start), and
// the start-up steps after Start.
const $ = (id) => document.getElementById(id);
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
let looked = false;
let selected = null;  // the url of the row picked; the last used one to begin with
let state = {};
setTimeout(() => { looked = true; render(); }, 4000);

/** What Start connects to: a typed address, else the selected row. */
const target = () => (!$('f').hidden && $('url').value.trim()) || selected;
function start() { const t = target(); if (t) window.pultDesktop.connect(t); }

$('more').addEventListener('click', () => { $('f').hidden = false; $('more').hidden = true; $('url').focus(); render(); });
$('url').addEventListener('input', () => render());
$('f').addEventListener('submit', (e) => { e.preventDefault(); start(); });
$('start').addEventListener('click', start);
$('x').addEventListener('click', () => window.pultDesktop.close());
addEventListener('keydown', (e) => {
  if (!document.body.classList.contains('pick')) return;
  if (e.key === 'Escape') window.pultDesktop.close();
  if (e.key === 'Enter' && e.target.tagName !== 'INPUT') start();
});

function render() {
  const s = state, pick = s.mode === 'pick';
  document.body.className = pick ? 'pick' : 'start';
  $('logo').width = $('logo').height = pick ? 64 : 96;
  $('pick').hidden = !pick;
  $('x').hidden = !pick;
  $('foot').textContent = s.foot ?? '';
  $('steps').replaceChildren(...(s.steps ?? []).map((t) => el('div', t.state, t.text)));
  $('problem').hidden = !s.problem;
  $('problem').textContent = s.problem ?? '';
  $('hint').textContent = s.problem ? 'Trying again… or pick another engine' : 'Engines on this network';
  const found = s.found ?? [];
  if (selected === null && found.some((p) => p.url === s.current)) selected = s.current;
  if (selected === null && found.length === 1) selected = found[0].url;
  $('start').disabled = !target();
  if (!found.length) {
    $('list').replaceChildren(el('div', 'empty', looked ? 'None found. Is it running, on this network? Enter address… connects by hand.' : 'Looking…'));
    return;
  }
  $('list').replaceChildren(...found.map((p) => {
    const b = el('button', 'row' + (p.url === selected ? ' sel' : ''));
    const t = el('div');
    const sub = p.local ? (p.running ? 'This Mac · engine running' : 'Engine built into Pult · starts with Start')
      : p.bare ? 'Not seen on the network' : `${p.name} · ${p.url.replace(/^https?:\/\/|\/$/g, '')}`;
    t.append(el('b', null, p.show || p.name), el('span', null, sub));
    b.append(t);
    if (p.url === s.current) b.append(el('span', 'tag', s.problem ? 'Last used · not answering' : 'Last used'));
    b.addEventListener('click', () => { selected = p.url; render(); });
    b.addEventListener('dblclick', start);
    return b;
  }));
}
window.pultDesktop.onState((s) => { state = s; render(); });
