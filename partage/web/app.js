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
let author = uuid(), name = '', busy = false, stopped = false, previous = '';
try {
  name = localStorage.getItem('name') || '';
  author = localStorage.getItem('author') || author;
  localStorage.setItem('author', author);
} catch {}
function show(note) {
  el('welcome').hidden = true;
  article.hidden = false;
  el('mode').textContent = note.mode === 'write' ? 'COLLABORATION' : 'LECTURE SEULE';
  el('add').hidden = note.mode !== 'write';
  el('title').textContent = note.title || 'Sans titre';
  const people = new Set();
  el('legend').replaceChildren();
  el('content').replaceChildren();
  for (const p of [{color:0,name:note.name,text:note.body}, ...note.posts]) {
    const label = document.createElement('b');
    label.className = 'c'+(p.color ? 1+(p.color-1)%5 : 0);
    label.textContent = p.name + (p.color ? '' : ' · propriétaire');
    if (!people.has(p.color)) {
      el('legend').append(label.cloneNode(true));
      people.add(p.color);
    }
    const block = document.createElement('div');
    block.className = label.className;
    block.append(label,document.createTextNode(p.text));
    el('content').append(block);
  }
}
let retry;
async function load(add=false) {
  if (busy || stopped || !name || !valid) return;
  busy = true;
  const draft = el('draft'), text = draft.value;
  if (add && retry?.text !== text) retry = {text,nonce:uuid()};
  el('add').querySelector('button').disabled = true;
  try {
    const result = await fetch('/api',{method:'POST',redirect:'error',headers:{'Content-Type':'application/json'},
      body:JSON.stringify(add ? {op:'append',key,name,author,...retry} : {op:'read',key}),
      signal:AbortSignal.timeout(15000)});
    if (result.status === 404) {
      stopped = true;
      article.hidden = el('join').hidden = true;
      el('content').replaceChildren();
      el('error').textContent = 'Lien invalide ou partage arrêté.';
      return;
    }
    if (!result.ok) throw Error();
    const data = await result.json();
    if (add) {
      if (draft.value === text) draft.value = '';
      retry = undefined;
    }
    const next = JSON.stringify(data);
    if (next !== previous && name) show(data);
    previous = next;
    if (!retry) el('error').textContent = '';
  } catch {
    el('error').textContent = add ? 'Ajout non confirmé. Ton texte est conservé. Réessaie.' : 'Connexion interrompue. Nouvel essai automatique…';
  } finally {
    busy = false;
    el('add').querySelector('button').disabled = false;
  }
}
el('add').onsubmit = e => { e.preventDefault(); if (el('draft').value.trim()) load(true); };
el('rename').onclick = () => {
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
  el('join').hidden = !!name;
  load();
  setInterval(() => { if (!document.hidden) load(); },6000);
} else if (location.hash || location.pathname.startsWith('/n/')) {
  el('error').textContent = 'Lien incomplet. Demande un nouveau lien.';
}
window.onhashchange = () => location.reload();
