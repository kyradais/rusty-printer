/* Rusty Printer — the dashboard of the server.
 *
 * Plain JavaScript, no framework. The page talks to the admin API of the server, which is
 * only reachable from this machine.
 *
 * The rules the page follows are the ones of docs/GUI-DESIGN.md:
 *   - the name of a profile cannot be the name of another profile,
 *   - a printer cannot be the printer of two profiles,
 *   - the PIN belongs to the profile,
 *   - a profile that is disabled cannot be installed on a client.
 */

'use strict';

const api = {
  async get(path) {
    const answer = await fetch(path, { headers: { 'Accept': 'application/json' } });
    if (!answer.ok) throw new Error(await textOf(answer));
    return answer.json();
  },
  async send(path, method, body) {
    const answer = await fetch(path, {
      method,
      headers: { 'Content-Type': 'application/json', 'Accept': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    if (!answer.ok) throw new Error(await textOf(answer));
    if (answer.status === 204) return null;
    return answer.json();
  },
};

async function textOf(answer) {
  try {
    const body = await answer.json();
    if (body && body.error) return body.error;
  } catch (_) { /* the body was not JSON */ }
  return `${answer.status} ${answer.statusText}`;
}

/* ------------------------------------------------------------- the state */

const state = {
  system: null,
  profiles: [],
  printers: [],
  clients: [],
  queues: [],
  editing: null,   // the profile being changed, or null for a new one
  pinning: null,   // the profile whose PIN is being set
};

/* ------------------------------------------------------------- the helpers */

const $ = (id) => document.getElementById(id);

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined && text !== null) node.textContent = String(text);
  return node;
}

function dot(kind) {
  const node = el('span', `dot dot-${kind}`);
  return node;
}

function toast(message, kind) {
  const stack = $('toasts');
  const node = el('div', `toast ${kind || ''}`);
  node.appendChild(el('span', '', message));
  stack.appendChild(node);
  setTimeout(() => {
    node.style.transition = 'opacity .3s ease, transform .3s ease';
    node.style.opacity = '0';
    node.style.transform = 'translateX(18px)';
    setTimeout(() => node.remove(), 320);
  }, 4200);
}

/* --------------------------------------------------------------- the theme */

function initTheme() {
  const key = 'rusty-printer.theme';
  let theme = document.documentElement.dataset.theme === 'light' ? 'light' : 'dark';
  let storageUnavailable = Boolean(window.__rustyPrinterThemeStorageUnavailable);
  try {
    const saved = localStorage.getItem(key);
    if (saved === 'light' || saved === 'dark') theme = saved;
  } catch (_) {
    storageUnavailable = true;
  }

  const button = $('theme-toggle');
  const meta = document.querySelector('meta[name="theme-color"]');
  const apply = (value) => {
    document.documentElement.dataset.theme = value;
    button.textContent = `Theme: ${value === 'light' ? 'Light' : 'Dark'}`;
    button.setAttribute('aria-pressed', String(value === 'light'));
    const next = value === 'light' ? 'dark' : 'light';
    button.setAttribute('aria-label', `Color theme: ${value}. Activate to switch to ${next}.`);
    button.title = `Switch to ${next} theme`;
    if (meta) meta.content = value === 'light' ? '#f5f7fb' : '#0b0f1a';
  };

  apply(theme);
  button.addEventListener('click', () => {
    theme = theme === 'light' ? 'dark' : 'light';
    apply(theme);
    try {
      localStorage.setItem(key, theme);
    } catch (_) {
      toast('Theme changed for this page, but browser storage could not save it.', 'warn');
    }
  });
  if (storageUnavailable) {
    toast('Browser storage is unavailable; the theme will not persist after reload.', 'warn');
  }
}

function stateTag(profile) {
  if (profile.enabled) return el('span', 'tag tag-good', 'ENABLED');
  return el('span', 'tag tag-mute', 'DISABLED');
}

function pinTag(profile) {
  if (profile.has_pin) return el('span', 'tag tag-accent', 'PIN');
  return el('span', 'tag tag-mute', 'no PIN');
}

/* -------------------------------------------------------------- the render */

function renderSystem() {
  const system = state.system;
  if (!system) return;
  $('ip-address').textContent = system.primary_address;
  $('server-status-text').textContent = 'running';
  const chip = $('server-status');
  chip.querySelector('.dot').className = 'dot dot-good';
  $('foot-info').textContent =
    `Rusty Printer ${system.version} · ${system.name} · ${system.hostname}`;

  // The program that does the printing is said when it is not there, because without it
  // nothing can be printed and the person has to know it.
  const warning = $('print-program-warning');
  if (system.print_program_ready) {
    warning.classList.add('hidden');
  } else {
    $('print-program-path').textContent = system.print_program || 'SumatraPDF.exe';
    warning.classList.remove('hidden');
  }
}

function renderProfiles() {
  const list = $('profile-list');
  list.textContent = '';
  $('profile-count').textContent = String(state.profiles.length);
  $('profile-empty').classList.toggle('hidden', state.profiles.length !== 0);

  for (const profile of state.profiles) {
    const row = el('div', 'row');

    const main = el('div', 'row-main');
    const title = el('div', 'row-title');
    title.appendChild(stateTag(profile));
    title.appendChild(el('span', 'name', profile.name));
    main.appendChild(title);

    const sub = el('div', 'row-sub');
    sub.appendChild(el('span', 'mono', profile.printer));
    sub.appendChild(el('span', 'sep', '·'));
    sub.appendChild(el('span', '', profile.waiting === 1 ? '1 job waiting' : `${profile.waiting} jobs waiting`));
    sub.appendChild(el('span', 'sep', '·'));
    sub.appendChild(pinTag(profile));
    main.appendChild(sub);

    const actions = el('div', 'row-actions');

    const toggle = el('button', 'btn btn-sm btn-quiet', profile.enabled ? 'Disable' : 'Enable');
    toggle.addEventListener('click', () => changeProfile(profile.id, { enabled: !profile.enabled }));
    actions.appendChild(toggle);

    const change = el('button', 'btn btn-sm btn-quiet', 'Change printer');
    change.addEventListener('click', () => openProfileWindow(profile));
    actions.appendChild(change);

    const props = el('button', 'btn btn-sm btn-quiet', 'Properties');
    props.addEventListener('click', () => openProfileWindow(profile, true));
    actions.appendChild(props);

    const pin = el('button', 'btn btn-sm btn-quiet', profile.has_pin ? 'Change PIN' : 'Set PIN');
    pin.addEventListener('click', () => openPinWindow(profile));
    actions.appendChild(pin);

    const queue = el('button', 'btn btn-sm btn-quiet', 'Queue');
    queue.addEventListener('click', () => openQueueWindow(profile));
    actions.appendChild(queue);

    const remove = el('button', 'btn btn-sm btn-danger', 'Delete');
    remove.addEventListener('click', () => deleteProfile(profile));
    actions.appendChild(remove);

    row.appendChild(main);
    row.appendChild(actions);
    list.appendChild(row);
  }
}

function renderClients() {
  const list = $('client-list');
  list.textContent = '';
  const live = state.clients.filter((c) => !c.revoked);
  $('client-count').textContent = String(live.length);
  $('client-empty').classList.toggle('hidden', live.length !== 0);

  for (const client of live) {
    const row = el('div', 'row');
    const main = el('div', 'row-main');
    const title = el('div', 'row-title');
    title.appendChild(el('span', 'name', client.name));
    main.appendChild(title);
    const sub = el('div', 'row-sub');
    sub.appendChild(el('span', '', client.last_seen ? `seen ${client.last_seen}` : 'not seen yet'));
    main.appendChild(sub);

    const actions = el('div', 'row-actions');
    const revoke = el('button', 'btn btn-sm btn-danger', 'Revoke');
    revoke.addEventListener('click', async () => {
      try {
        await api.send(`/admin/api/clients/${encodeURIComponent(client.id)}`, 'DELETE');
        toast(`the token of ${client.name} was taken away`, 'good');
        await load();
      } catch (error) {
        toast(String(error.message), 'bad');
      }
    });
    actions.appendChild(revoke);

    row.appendChild(main);
    row.appendChild(actions);
    list.appendChild(row);
  }
}

function jobRow(job) {
  const row = el('div', 'row');
  const main = el('div', 'row-main');
  const title = el('div', 'row-title');

  const kind = job.state === 'printing' ? 'warn' : job.state === 'done' ? 'good'
    : job.state === 'failed' ? 'bad' : 'mute';
  title.appendChild(dot(kind));
  title.appendChild(el('span', 'name', job.doc_name || `job #${job.id}`));
  main.appendChild(title);

  const sub = el('div', 'row-sub');
  sub.appendChild(el('span', '', `#${job.id}`));
  sub.appendChild(el('span', 'sep', '·'));
  sub.appendChild(el('span', '', job.state));
  if (job.position) {
    sub.appendChild(el('span', 'sep', '·'));
    sub.appendChild(el('span', '', `waiting #${job.position}`));
  }
  if (job.reason) {
    sub.appendChild(el('span', 'sep', '·'));
    sub.appendChild(el('span', '', job.reason));
  }
  main.appendChild(sub);

  const actions = el('div', 'row-actions');
  if (job.state === 'queued' || job.state === 'printing') {
    const cancel = el('button', 'btn btn-sm btn-danger', 'Cancel');
    cancel.addEventListener('click', async () => {
      try {
        await api.send(`/admin/api/jobs/${job.id}/cancel`, 'POST');
        toast(`the job #${job.id} was taken away`, 'good');
        await load();
      } catch (error) {
        toast(String(error.message), 'bad');
      }
    });
    actions.appendChild(cancel);
  }
  row.appendChild(main);
  row.appendChild(actions);
  return row;
}

function renderQueue() {
  const list = $('queue-list');
  list.textContent = '';
  const jobs = state.queues.flatMap((q) => q.jobs || []);
  $('queue-count').textContent = String(jobs.length);
  $('queue-empty').classList.toggle('hidden', jobs.length !== 0);

  for (const queue of state.queues) {
    if (!queue.jobs || queue.jobs.length === 0) continue;
    for (const job of queue.jobs) {
      const row = jobRow(job);
      row.querySelector('.row-title').insertBefore(
        el('span', 'tag tag-mute', queue.profile_name), row.querySelector('.dot').nextSibling);
      list.appendChild(row);
    }
  }
}

/* ------------------------------------------------------- the profile window */

function fillPrinterSelect(selected) {
  const select = $('f-printer');
  select.textContent = '';
  const empty = el('option', '', '— choose a printer —');
  empty.value = '';
  select.appendChild(empty);

  for (const printer of state.printers) {
    const option = el('option', '', printer.name +
      (printer.used_by ? `  — in use by “${printer.used_by}”` : '') +
      (printer.online ? '' : '  (offline)'));
    option.value = printer.name;
    if (printer.name === selected) option.selected = true;
    // A printer that another profile uses cannot be picked. It is shown, so the person sees
    // that it is there and why it cannot be used.
    if (printer.used_by && (!state.editing || printer.used_by !== state.editing.name)) {
      option.disabled = true;
    }
    select.appendChild(option);
  }
  if (!state.printers.length) {
    const option = el('option', '', '— no printer was found —');
    option.value = '';
    select.appendChild(option);
  }
}

function openProfileWindow(profile, propertiesOnly) {
  state.editing = profile || null;
  $('modal-title').textContent = profile
    ? (propertiesOnly ? `Properties of ${profile.name}` : `Change ${profile.name}`)
    : 'New profile';
  $('profile-error').classList.add('hidden');

  $('f-name').value = profile ? profile.name : '';
  fillPrinterSelect(profile ? profile.printer : '');
  $('f-pin').value = '';
  $('f-pin').placeholder = profile && profile.has_pin ? 'leave empty to keep it' : '4 to 8 digits';
  $('f-pin').disabled = Boolean(profile);

  const defaults = profile ? profile.defaults : {};
  $('f-copies').value = defaults.copies || 1;
  $('f-sides').value = defaults.sides || 'simplex';
  $('f-media').value = defaults.media || 'a4';
  $('f-color').value = defaults.color || 'color';
  $('f-orientation').value = defaults.orientation || 'portrait';

  $('modal-profile').classList.remove('hidden');
  setTimeout(() => $('f-name').focus(), 40);
}

function closeProfileWindow() {
  $('modal-profile').classList.add('hidden');
  state.editing = null;
}

async function saveProfile() {
  const error = $('profile-error');
  error.classList.add('hidden');

  const name = $('f-name').value.trim();
  const printer = $('f-printer').value;

  if (!name) return showError('the name of the profile cannot be empty');
  if (!printer) return showError('choose the printer of the profile');

  const defaults = {
    copies: Number($('f-copies').value) || 1,
    sides: $('f-sides').value,
    media: $('f-media').value,
    color: $('f-color').value,
    orientation: $('f-orientation').value,
  };

  try {
    if (state.editing) {
      const body = { name, printer, defaults };
      if (!$('f-pin').disabled) body.enabled = state.editing.enabled;
      await api.send(`/admin/api/profiles/${encodeURIComponent(state.editing.id)}`, 'PATCH', body);
      toast(`the profile ${name} was changed`, 'good');
    } else {
      const body = { name, printer, defaults };
      const pin = $('f-pin').value.trim();
      if (pin) body.pin = pin;
      await api.send('/admin/api/profiles', 'POST', body);
      toast(`the profile ${name} was made`, 'good');
    }
    closeProfileWindow();
    await load();
  } catch (err) {
    showError(String(err.message));
  }

  function showError(text) {
    error.textContent = text;
    error.classList.remove('hidden');
  }
}

async function changeProfile(id, body) {
  try {
    await api.send(`/admin/api/profiles/${encodeURIComponent(id)}`, 'PATCH', body);
    toast('the profile was changed', 'good');
    await load();
  } catch (error) {
    toast(String(error.message), 'bad');
  }
}

async function deleteProfile(profile) {
  const warning = profile.waiting
    ? ` There are ${profile.waiting} jobs waiting for it, and they will be lost.`
    : '';
  if (!confirm(`Delete the profile “${profile.name}”?\n\nThe clients that have it installed take the printer away on their side too.${warning}`)) return;
  try {
    await api.send(`/admin/api/profiles/${encodeURIComponent(profile.id)}`, 'DELETE');
    toast(`the profile ${profile.name} was deleted`, 'good');
    await load();
  } catch (error) {
    toast(String(error.message), 'bad');
  }
}

/* ------------------------------------------------------------ the PIN window */

function openPinWindow(profile) {
  state.pinning = profile;
  $('pin-title').textContent = `PIN of ${profile.name}`;
  $('pin-value').value = '';
  $('pin-value').placeholder = profile.has_pin ? 'leave empty to take it away' : '4 to 8 digits';
  $('pin-error').classList.add('hidden');
  $('modal-pin').classList.remove('hidden');
  setTimeout(() => $('pin-value').focus(), 40);
}

async function savePin() {
  const error = $('pin-error');
  error.classList.add('hidden');
  const pin = $('pin-value').value.trim();
  try {
    const body = pin ? { pin } : {};
    await api.send(`/admin/api/profiles/${encodeURIComponent(state.pinning.id)}/pin`, 'PUT', body);
    toast(pin ? 'the PIN was set' : 'the PIN was taken away', 'good');
    $('modal-pin').classList.add('hidden');
    await load();
  } catch (err) {
    error.textContent = String(err.message);
    error.classList.remove('hidden');
  }
}

/* ---------------------------------------------------------- the queue window */

async function openQueueWindow(profile) {
  $('queue-title').textContent = `Queue of ${profile.name}`;
  $('modal-queue').classList.remove('hidden');
  const detail = $('queue-detail');
  detail.textContent = '';
  $('queue-detail-empty').classList.add('hidden');
  try {
    const answer = await api.get(`/admin/api/queue/${encodeURIComponent(profile.id)}`);
    const jobs = answer.jobs || [];
    $('queue-detail-empty').classList.toggle('hidden', jobs.length !== 0);
    for (const job of jobs) detail.appendChild(jobRow(job));
  } catch (error) {
    toast(String(error.message), 'bad');
  }
}

/* --------------------------------------------------------------- the loading */

async function load() {
  try {
    const [system, profiles, printers, clients, queues] = await Promise.all([
      api.get('/admin/api/system'),
      api.get('/admin/api/profiles'),
      api.get('/admin/api/printers'),
      api.get('/admin/api/clients'),
      api.get('/admin/api/queue'),
    ]);
    state.system = system;
    state.profiles = profiles.profiles || [];
    state.printers = printers.printers || [];
    state.clients = clients.clients || [];
    state.queues = queues.queues || [];
    renderSystem();
    renderProfiles();
    renderClients();
    renderQueue();
  } catch (error) {
    const chip = $('server-status');
    chip.querySelector('.dot').className = 'dot dot-bad';
    $('server-status-text').textContent = 'not answering';
  }
}

/* ------------------------------------------------------------------ the wiring */

function wire() {
  $('refresh').addEventListener('click', load);
  $('new-profile').addEventListener('click', () => openProfileWindow(null));
  $('new-profile-empty').addEventListener('click', () => openProfileWindow(null));

  $('copy-address').addEventListener('click', async () => {
    const address = state.system ? state.system.primary_address : '';
    if (!address) return;
    try {
      await navigator.clipboard.writeText(address);
      toast(`${address} was put in the clipboard`, 'good');
    } catch (_) {
      toast(address, 'warn');
    }
  });

  $('modal-close').addEventListener('click', closeProfileWindow);
  $('modal-cancel').addEventListener('click', closeProfileWindow);
  $('modal-save').addEventListener('click', saveProfile);

  $('pin-close').addEventListener('click', () => $('modal-pin').classList.add('hidden'));
  $('pin-cancel').addEventListener('click', () => $('modal-pin').classList.add('hidden'));
  $('pin-save').addEventListener('click', savePin);

  $('queue-close').addEventListener('click', () => $('modal-queue').classList.add('hidden'));
  $('queue-close-2').addEventListener('click', () => $('modal-queue').classList.add('hidden'));

  for (const id of ['modal-profile', 'modal-pin', 'modal-queue']) {
    $(id).addEventListener('click', (event) => {
      if (event.target === $(id)) $(id).classList.add('hidden');
    });
  }

  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape') return;
    for (const id of ['modal-profile', 'modal-pin', 'modal-queue']) {
      $(id).classList.add('hidden');
    }
  });

  $('f-name').addEventListener('keydown', (event) => {
    if (event.key === 'Enter') saveProfile();
  });
  $('pin-value').addEventListener('keydown', (event) => {
    if (event.key === 'Enter') savePin();
  });
}

wire();
initTheme();
load();
// The queue changes while the server works, so the page looks at it now and then.
setInterval(load, 5000);
