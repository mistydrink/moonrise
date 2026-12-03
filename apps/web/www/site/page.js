const $ = (s, r = document) => r.querySelector(s);
const okEmail = (v) => /^[^\s@<>"]+@[^\s@<>"]+\.[^\s@<>"]+$/.test(v.trim());
const page = document.documentElement.dataset.page;

function say(text, err) {
  const n = $('.note');
  if (!n) return;
  n.textContent = text;
  n.classList.toggle('err', !!err);
}

function signin() {
  const f = $('.form');
  const input = $('input[type=email]', f);
  const btn = $('button', f);
  if (new URLSearchParams(location.search).has('expired')) say('That link has expired or was already used. Send a new one.', true);
  input.addEventListener('blur', () => {
    if (!input.value) return;
    const good = okEmail(input.value);
    input.setAttribute('aria-invalid', String(!good));
    say(good ? '' : 'That email is missing something.', !good);
  });
  f.addEventListener('submit', async (e) => {
    e.preventDefault();
    if (btn.disabled) return;
    if (!okEmail(input.value)) {
      input.setAttribute('aria-invalid', 'true');
      say('That email is missing something.', true);
      input.focus();
      return;
    }
    btn.disabled = true;
    say('');
    try {
      const r = await fetch('/api/signin', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email: input.value.trim(), company: $('input[name=company]', f).value }) });
      if (r.status === 202) {
        f.replaceWith(Object.assign(document.createElement('p'), { className: 'lede', textContent: `Check ${input.value.trim()} for a sign-in link. It works once, for 15 minutes.` }));
        return;
      }
      if (r.status === 429) say('Too many tries from here. Give it a minute and send again.', true);
      else if (r.status === 422) say('That email is missing something.', true);
      else say("Moonrise couldn't send the link. Send it again.", true);
    } catch {
      say("Couldn't reach Moonrise. Check your connection and send again.", true);
    }
    btn.disabled = false;
  });
}

async function account() {
  let r;
  try {
    r = await fetch('/api/account', { cache: 'no-store', credentials: 'include' });
  } catch {
    say("Couldn't reach Moonrise. Reload to try again.", true);
    return;
  }
  if (r.status === 401) {
    location.replace('./signin.html');
    return;
  }
  if (!r.ok) {
    say("Couldn't load your account. Reload to try again.", true);
    return;
  }
  const a = await r.json();
  $('[data-k=email]').textContent = a.email;
  $('[data-k=position]').textContent = a.position ? `#${a.position}` : '—';
  $('[data-k=since]').textContent = a.since || '—';
  $('[data-k=plan]').textContent = a.paid ? 'Moonrise' : 'Waitlist';
  $('.app-link').hidden = !a.paid;
  $('.acct').hidden = false;
  $('.out').addEventListener('click', async (e) => {
    const b = e.currentTarget;
    b.disabled = true;
    try {
      await fetch('/api/session', { method: 'DELETE', credentials: 'include' });
      location.replace('./');
    } catch {
      b.disabled = false;
      say("Couldn't sign out. Try again.", true);
    }
  });
}

if (page === 'signin') signin();
if (page === 'account') account();
