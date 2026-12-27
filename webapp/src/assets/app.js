const $ = (selector, from = document) => from.querySelector(selector);
const $$ = (selector, from = document) => [...from.querySelectorAll(selector)];
const lang = document.documentElement.lang;
const th = lang === 'th';
const store = (key, value) => { try { localStorage.setItem(key, value); } catch { /* blocked */ } };

$('.lang').addEventListener('click', (event) => store('lang', event.currentTarget.dataset.lang));

$('.theme').addEventListener('click', () => {
  const root = document.documentElement;
  const dark = root.dataset.theme ? root.dataset.theme === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
  root.dataset.theme = dark ? 'light' : 'dark';
  store('theme', root.dataset.theme);
});

const menu = $('.menu');
menu.addEventListener('click', () => {
  const open = menu.getAttribute('aria-expanded') !== 'true';
  menu.setAttribute('aria-expanded', String(open));
  $('#nav').classList.toggle('open', open);
});

for (const tabs of $$('.tabs')) {
  const buttons = $$('[role=tab]', tabs);
  const select = (chosen) => {
    for (const button of buttons) {
      const on = button === chosen;
      button.setAttribute('aria-selected', String(on));
      button.tabIndex = on ? 0 : -1;
      document.getElementById(button.getAttribute('aria-controls')).hidden = !on;
    }
  };
  for (const [index, button] of buttons.entries()) {
    button.addEventListener('click', () => select(button));
    button.addEventListener('keydown', (event) => {
      const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
      if (!step) return;
      const next = buttons[(index + step + buttons.length) % buttons.length];
      select(next);
      next.focus();
    });
  }
  // Tabs of operating systems open on the one of the reader.
  select(buttons.find((button) => button.dataset.os && navigator.userAgent.includes(button.dataset.os)) ?? buttons[0]);
}

for (const figure of $$('figure.code')) {
  if (!navigator.clipboard) break;
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'copy';
  button.textContent = th ? 'คัดลอก' : 'Copy';
  button.addEventListener('click', async () => {
    await navigator.clipboard.writeText($('code', figure).textContent);
    button.textContent = th ? 'คัดลอกแล้ว' : 'Copied';
    setTimeout(() => { button.textContent = th ? 'คัดลอก' : 'Copy'; }, 1500);
  });
  figure.append(button);
}

const filter = $('.filter');
filter?.addEventListener('input', () => {
  const wanted = filter.value.trim().toLowerCase();
  for (const item of $$('.modules li')) item.hidden = !item.textContent.toLowerCase().includes(wanted);
});

const dialog = $('dialog.search');
const input = $('input', dialog);
const list = $('ul', dialog);
let index = null;

async function open() {
  dialog.showModal();
  input.focus();
  index ??= fetch(`/assets/search-${lang}.json`).then((response) => response.json());
  show();
}

async function show() {
  if (!index) return;
  const entries = await index;
  const words = input.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const score = (entry) => {
    const title = entry.t.toLowerCase();
    if (!words.every((word) => `${title} ${entry.s.toLowerCase()}`.includes(word))) return -1;
    return words.reduce((sum, word) => sum + (title.startsWith(word) ? 3 : title.includes(word) ? 2 : 0), entry.k === 'page' ? 1 : 0);
  };
  const found = words.length
    ? entries.map((entry) => [score(entry), entry]).filter(([points]) => points >= 0).sort((a, b) => b[0] - a[0]).slice(0, 20).map(([, entry]) => entry)
    : entries.filter((entry) => entry.k === 'page').slice(0, 9);
  list.replaceChildren(...found.map((entry) => {
    const item = document.createElement('li');
    const link = document.createElement('a');
    link.href = entry.u;
    const name = document.createElement('b');
    name.textContent = entry.t;
    const where = document.createElement('small');
    where.textContent = entry.k === 'api' ? 'API' : entry.k === 'section' ? entry.s : '';
    link.append(name, where);
    link.addEventListener('click', () => dialog.close());
    item.append(link);
    return item;
  }));
  if (!found.length) list.append(Object.assign(document.createElement('li'), { className: 'none', textContent: list.dataset.empty }));
}

$('.search-open').addEventListener('click', open);
input.addEventListener('input', show);
input.addEventListener('keydown', (event) => {
  if (event.key === 'Enter') { event.preventDefault(); $('a', list)?.click(); }
});
dialog.addEventListener('click', (event) => { if (event.target === dialog) dialog.close(); });
addEventListener('keydown', (event) => {
  const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName);
  if (!dialog.open && ((event.key === '/' && !typing) || (event.key === 'k' && (event.metaKey || event.ctrlKey)))) {
    event.preventDefault();
    open();
  }
});
