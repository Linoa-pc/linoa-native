const RECENT_KEY = 'linoa.native.recentServers.v1';
const form = document.getElementById('open-form');
const input = document.getElementById('server-url');
const errorEl = document.getElementById('error');
const recentWrap = document.getElementById('recent-wrap');
const recentList = document.getElementById('recent-list');
const clearBtn = document.getElementById('clear-recent');

function normalizeServer(raw) {
  let value = String(raw || '').trim();
  if (!value) return null;
  if (!/^[a-z][a-z0-9+.-]*:\/\//i.test(value)) {
    let host = value;
    try {
      host = new URL('https://' + value).hostname;
    } catch {
      return null;
    }
    const local = host === 'localhost' || host === '127.0.0.1' || host === '::1';
    value = (local ? 'http://' : 'https://') + value;
  }
  try {
    const u = new URL(value);
    if (u.protocol !== 'https:' && u.protocol !== 'http:') return null;
    return u.origin;
  } catch {
    return null;
  }
}

function loadRecent() {
  try {
    const raw = localStorage.getItem(RECENT_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter((x) => typeof x === 'string') : [];
  } catch {
    return [];
  }
}

function saveRecent(list) {
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(list.slice(0, 8)));
  } catch {
    // ignore
  }
}

function openServer(url) {
  const normalized = normalizeServer(url);
  if (!normalized) {
    errorEl.textContent = '有効な http(s) のサーバーURLを入力してください / Enter a valid http(s) server URL.';
    errorEl.hidden = false;
    return;
  }
  errorEl.hidden = true;
  const recent = loadRecent().filter((x) => x !== normalized);
  recent.unshift(normalized);
  saveRecent(recent);
  // Push instead of replace so Android's back button returns to the server selector.
  window.location.assign(normalized);
}

function renderRecent() {
  const recent = loadRecent();
  recentWrap.hidden = recent.length === 0;
  recentList.innerHTML = '';
  for (const url of recent) {
    const li = document.createElement('li');
    li.className = 'recent-item';
    const span = document.createElement('span');
    span.className = 'recent-url';
    span.textContent = url;
    const actions = document.createElement('div');
    actions.className = 'recent-actions';
    const openBtn = document.createElement('button');
    openBtn.type = 'button';
    openBtn.className = 'primary';
    openBtn.textContent = '開く';
    openBtn.addEventListener('click', () => openServer(url));
    const removeBtn = document.createElement('button');
    removeBtn.type = 'button';
    removeBtn.textContent = '×';
    removeBtn.title = '履歴から削除';
    removeBtn.addEventListener('click', () => {
      saveRecent(loadRecent().filter((x) => x !== url));
      renderRecent();
    });
    actions.append(openBtn, removeBtn);
    li.append(span, actions);
    recentList.append(li);
  }
}

form.addEventListener('submit', (e) => {
  e.preventDefault();
  openServer(input.value);
});

clearBtn.addEventListener('click', () => {
  saveRecent([]);
  renderRecent();
});

const params = new URLSearchParams(window.location.search);
const preset = params.get('server');
if (preset) input.value = preset;
renderRecent();
input.focus();
