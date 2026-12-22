'use strict';
const el = id => document.getElementById(id);
const ua = navigator.userAgent;
const site = 'https://calepinnote.net/';
const platform = /Android/i.test(ua) ? 'Android'
  : /iPhone|iPad|iPod/.test(ua) || (/Mac/.test(ua) && navigator.maxTouchPoints > 1) ? 'iOS'
  : /Windows/.test(ua) ? 'Windows' : /Mac/.test(ua) ? 'macOS' : /Linux/.test(ua) ? 'Linux' : '';
el('download').href = ({
  Android:'https://play.google.com/store/apps/details?id=ca.calepin',
  iOS:'https://apps.apple.com/app/id6846209533',
  Linux:'https://snapcraft.io/calepin',
  Windows:'/download/windows',macOS:'/download/mac'
})[platform] || site+'#telecharger';
if (platform) el('download').append(' · '+platform);

const key = location.hash.slice(1);
const article = document.querySelector('article');
const valid = /^[a-zA-Z0-9_-]{43}$/.test(key);
const uuid = () => crypto.randomUUID().replaceAll('-', '');
let ready = false, name = '', busy = false, stopped = false, previous = '';
try {
  name = localStorage.getItem('name') || '';
} catch {}
const draft = el('draft');
const storage = 'calepin-draft:' + key;
let session = uuid(), dirty = false, saving, composing = false;
try {
  const pending = JSON.parse(sessionStorage.getItem(storage));
  if (pending) {
    session = pending.session;
    draft.value = pending.text;
    dirty = true;
  }
} catch {}
function size() {
  if (CSS.supports('field-sizing', 'content')) return;
  draft.style.height = 'auto';
  draft.style.height = draft.scrollHeight + 'px';
}
const ink = n => 'c'+(n ? 1+(n-1)%5 : 0);
// Server-side list continuation inserts a checkbox after the bullet.
// Keep the caret on the same word, including when several rows changed.
function syncDraft(note) {
  if (dirty || composing) return;
  const text = note.active ? note.posts.find(p => p.id === note.active)?.text : "";
  if (text === undefined || text === draft.value) return;
  const before = draft.value.split('\n'), after = text.split('\n');
  function offset(position) {
    let start = 0, delta = 0;
    for (let i = 0; i < before.length && i < after.length; i++) {
      const change = after[i].length - before[i].length;
      if (position <= start + before[i].length) {
        if (position > start + before[i].search(/\S/)) delta += change;
        break;
      }
      delta += change;
      start += before[i].length + 1;
    }
    return position + delta;
  }
  const start = offset(draft.selectionStart), end = offset(draft.selectionEnd);
  const direction = draft.selectionDirection;
  draft.value = text;
  draft.setSelectionRange(start, end, direction);
  size();
}
function show(note) {
  el('welcome').hidden = el('open').hidden = true;
  article.hidden = false;
  el('mode').textContent = note.mode === 'write' ? 'COLLABORATION' : 'LECTURE SEULE';
  draft.hidden = note.mode !== 'write';
  el('title').textContent = note.title || 'Sans titre';
  const people = new Set();
  let section = el('content'), color;
  section.replaceChildren();
  el('after').replaceChildren();
  el('legend').replaceChildren();
  for (const p of [{color:0,name:note.name,text:note.body}, ...note.posts]) {
    if (!people.has(p.color)) {
      const label = document.createElement('b');
      label.className = ink(p.color);
      label.textContent = p.name + (p.color ? '' : ' · propriétaire');
      el('legend').append(label);
      people.add(p.color);
    }
    if (note.active && p.id === note.active) {
      color = p.color;
      section = el('after');
    } else {
      const block = document.createElement('div');
      block.className = ink(p.color);
      block.textContent = p.text;
      section.append(block);
    }
  }
  draft.className = ink(color ?? people.size);
  size();
}
function schedule(ms) {
  clearTimeout(saving);
  saving = setTimeout(load, ms);
}
async function load() {
  if (busy || stopped || !name || !valid) return;
  busy = true;
  const text = draft.value, write = !draft.hidden && dirty && !composing;
  try {
    const options = {method:'POST',redirect:'error',credentials:'same-origin',headers:{'Content-Type':'application/json'}};
    if (!ready) {
      const init = await fetch('/api',{...options,body:JSON.stringify({op:'browser'}), signal:AbortSignal.timeout(15000)});
      if (!init.ok) throw Error();
      ready = true;
    }
    const result = await fetch('/api',{...options,
      body:JSON.stringify({op:write?'write':'read',key,name,web:true,session,text:write?text:undefined}),
      signal:AbortSignal.timeout(15000)});
    if (result.status === 428) {
      stopped = true;
      el('error').textContent = 'Autorise les cookies pour ce site puis recharge la page. Aucune nouvelle place n’a été prise.';
      return;
    }
    if (result.status === 404 || result.status === 409) {
      stopped = true;
      article.hidden = el('join').hidden = true;
      el('content').replaceChildren();
      el('after').replaceChildren();
      el('open').hidden = true;
      el('error').textContent = result.status === 409
        ? 'Cette invitation a déjà été utilisée. Reviens dans le navigateur ou l’application du premier accès, ou demande un nouveau lien au propriétaire.'
        : 'Lien invalide ou partage arrêté.';
      return;
    }
    if (!result.ok) throw Error();
    const data = await result.json();
    if (write && draft.value === text) {
      dirty = false;
      try { sessionStorage.removeItem(storage); } catch {}
    }
    syncDraft(data);
    const next = JSON.stringify(data);
    if (next !== previous && name) show(data);
    previous = next;
    el('error').textContent = '';
  } catch {
    el('error').textContent = dirty ? 'Texte non enregistré. Nouvel essai automatique…' : 'Connexion interrompue. Nouvel essai automatique…';
  } finally {
    busy = false;
    if (dirty && !draft.hidden && !stopped) schedule(el('error').textContent ? 6000 : 800);
  }
}
draft.oncompositionstart = () => { composing = true; };
draft.oncompositionend = () => { composing = false; schedule(800); };
draft.oninput = () => {
  dirty = true;
  try { sessionStorage.setItem(storage, JSON.stringify({session,text:draft.value})); } catch {}
  size();
  schedule(800);
};
draft.onblur = () => { if (dirty) load(); };
window.addEventListener('beforeunload', e => {
  if (dirty && !stopped) { e.preventDefault(); e.returnValue = true; }
});
window.addEventListener('resize', size);
document.addEventListener('visibilitychange', () => { if (dirty || !document.hidden) load(); });
el('rename').onclick = () => {
  if (busy || dirty) return;
  article.hidden = true;
  el('name').value = name;
  name = previous = '';
  el('welcome').hidden = el('join').hidden = false;
  el('name').focus();
};
el('join').onsubmit = e => {
  e.preventDefault();
  name = el('name').value.trim();
  if (!name) return;
  try {localStorage.setItem('name',name);} catch {}
  previous = '';
  load();
};
if (valid) {
  el('open').href = 'calepin://shared/#'+key;
  el('open').hidden = false;
  el('join').hidden = !!name || stopped;
  if (!document.hidden) load();
  setInterval(() => { if (!document.hidden) load(); },6000);
} else if (location.hash || location.pathname.startsWith('/n/')) {
  el('error').textContent = 'Lien incomplet. Demande un nouveau lien.';
}
window.onhashchange = () => location.reload();
