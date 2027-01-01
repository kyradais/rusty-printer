// The dashboard of the client.
//
// It talks to the control API of the client, which is on `127.0.0.1` and is not open to the
// network. There is no framework and no build step: the page is plain HTML, CSS and
// JavaScript, and it is inside the binary.

const API = "/control/api";

const state = {
  servers: [],
  installed: [],
  scan: null,
  modal: null,
  settingsProfileId: null,
};

function initTheme() {
  const key = "rusty-printer.theme";
  let theme = document.documentElement.dataset.theme === "light" ? "light" : "dark";
  let storageUnavailable = Boolean(window.__rustyPrinterThemeStorageUnavailable);
  try {
    const saved = localStorage.getItem(key);
    if (saved === "light" || saved === "dark") theme = saved;
  } catch (_) {
    storageUnavailable = true;
  }

  const button = document.getElementById("theme-toggle");
  const meta = document.querySelector('meta[name="theme-color"]');
  const apply = (value) => {
    document.documentElement.dataset.theme = value;
    button.textContent = `Theme: ${value === "light" ? "Light" : "Dark"}`;
    button.setAttribute("aria-pressed", String(value === "light"));
    const next = value === "light" ? "dark" : "light";
    button.setAttribute("aria-label", `Color theme: ${value}. Activate to switch to ${next}.`);
    button.title = `Switch to ${next} theme`;
    if (meta) meta.content = value === "light" ? "#f5f7fb" : "#0b0f1a";
  };

  apply(theme);
  button.addEventListener("click", () => {
    theme = theme === "light" ? "dark" : "light";
    apply(theme);
    try {
      localStorage.setItem(key, theme);
    } catch (_) {
      toast("Theme changed for this page, but browser storage could not save it.", "warn");
    }
  });
  if (storageUnavailable) {
    toast("Browser storage is unavailable; the theme will not persist after reload.", "warn");
  }
}

// ---------------------------------------------------------------------------
// The little helpers
// ---------------------------------------------------------------------------

async function call(path, options = {}) {
  const response = await fetch(API + path, {
    headers: { "content-type": "application/json" },
    ...options,
  });
  const text = await response.text();
  let body = {};
  if (text) {
    try {
      body = JSON.parse(text);
    } catch (e) {
      body = { error: text };
    }
  }
  if (!response.ok) {
    throw new Error(body.error || `the server answered ${response.status}`);
  }
  return body;
}

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined && text !== null) node.textContent = text;
  return node;
}

function toast(text, kind = "") {
  const node = el("div", `toast ${kind}`.trim(), text);
  document.getElementById("toasts").appendChild(node);
  setTimeout(() => node.remove(), 4200);
}

// ---------------------------------------------------------------------------
// The top of the page
// ---------------------------------------------------------------------------

async function loadSystem() {
  try {
    const info = await call("/system");
    document.getElementById("hostname").textContent = info.hostname || "client";
    document.getElementById("server-count").textContent =
      `${info.servers} server${info.servers === 1 ? "" : "s"}`;
    document.getElementById("printer-count").textContent =
      `${info.installed} printer${info.installed === 1 ? "" : "s"}`;
  } catch (e) {
    // The page still works without the count.
  }
}

// ---------------------------------------------------------------------------
// The servers
// ---------------------------------------------------------------------------

async function loadServers() {
  const box = document.getElementById("servers");
  let body;
  try {
    body = await call("/servers");
  } catch (e) {
    box.textContent = "";
    box.appendChild(el("p", "empty", `The list of the servers cannot be read: ${e.message}`));
    return;
  }
  state.servers = body.servers || [];
  box.textContent = "";

  if (state.servers.length === 0) {
    box.appendChild(el("p", "empty", "There is no server yet. Give the address of the server below and press Scan."));
    return;
  }

  for (const server of state.servers) {
    const row = el("div", "server-row");
    row.appendChild(el("span", `dot ${server.paired ? "on" : "off"}`));
    const names = el("div");
    names.appendChild(el("div", "server-name", server.name));
    names.appendChild(el("div", "server-addr", server.address));
    row.appendChild(names);

    const actions = el("div", "server-actions");
    const scan = el("button", "btn small", "Scan profiles");
    scan.addEventListener("click", () => {
      document.getElementById("scan-address").value = server.address;
      document.getElementById("scan-name").value = server.name;
      doScan();
    });
    actions.appendChild(scan);

    const remove = el("button", "btn small danger", "Remove");
    remove.addEventListener("click", async () => {
      // The server is taken out of the list, so the person is asked first.
      const sure = await confirmDialog(
        "Take the server away",
        `The server '${server.name}' is taken out of the list of this machine. The printers that were installed from it are left alone. Is that what you want?`,
        "Take away"
      );
      if (!sure) return;

      try {
        await call(`/servers/${encodeURIComponent(server.name)}`, { method: "DELETE" });
        toast(`The server '${server.name}' is gone.`, "ok");
        await refresh();
      } catch (e) {
        toast(e.message, "bad");
      }
    });
    actions.appendChild(remove);

    row.appendChild(actions);
    box.appendChild(row);
  }
}

// ---------------------------------------------------------------------------
// The scan
// ---------------------------------------------------------------------------

async function doScan() {
  const address = document.getElementById("scan-address").value.trim();
  const name = document.getElementById("scan-name").value.trim();
  if (!address) {
    toast("Give the address of the server.", "bad");
    return;
  }
  const button = document.getElementById("btn-scan");
  button.disabled = true;
  button.textContent = "Scanning...";

  const message = document.getElementById("scan-message");
  const profiles = document.getElementById("scan-profiles");
  profiles.textContent = "";
  message.hidden = false;
  message.className = "message";
  message.textContent = "Looking for the server...";

  try {
    const result = await call("/servers/scan", {
      method: "POST",
      body: JSON.stringify({ address, name }),
    });
    state.scan = result;
    message.className = `message ${result.reachable ? "ok" : "bad"}`;
    message.textContent = result.message;

    for (const profile of result.profiles || []) {
      profiles.appendChild(profileCard(profile, result.name));
    }
    if (result.reachable) {
      await refresh();
    }
  } catch (e) {
    message.className = "message bad";
    message.textContent = e.message;
  } finally {
    button.disabled = false;
    button.textContent = "Scan";
  }
}

function profileCard(profile, server) {
  const card = el("div", "card");
  if (profile.blocked) card.classList.add("blocked");

  card.appendChild(el("h3", null, profile.name));

  const tags = el("div", "tags");
  tags.appendChild(el("span", `tag ${profile.enabled ? "ok" : "bad"}`,
    profile.enabled ? "on" : "off"));
  if (profile.has_pin) tags.appendChild(el("span", "tag warn", "PIN"));
  if (profile.installed) tags.appendChild(el("span", "tag ok", "installed"));
  card.appendChild(tags);

  card.appendChild(el("div", "printer", profile.printer_name));
  if (profile.blocked) card.appendChild(el("div", "why", profile.blocked));

  const actions = el("div", "actions");
  if (profile.installed) {
    const remove = el("button", "btn small danger", "Uninstall");
    remove.addEventListener("click", () => uninstall(server, profile));
    actions.appendChild(remove);
  } else {
    const install = el("button", "btn small primary", "Install");
    if (profile.blocked) {
      install.disabled = true;
    } else {
      install.addEventListener("click", () => installProfile(server, profile));
    }
    actions.appendChild(install);
  }
  card.appendChild(actions);
  return card;
}

function installProfile(server, profile) {
  if (profile.has_pin) {
    openModal(
      "Install the printer",
      `The profile '${profile.name}' has a PIN. Give it to install the printer.`,
      true,
      async (pin) => {
        await doInstall(server, profile, pin);
      }
    );
  } else {
    doInstall(server, profile, "");
  }
}

async function doInstall(server, profile, pin) {
  try {
    const result = await call(
      `/profiles/${encodeURIComponent(server)}/${encodeURIComponent(profile.id)}/install`,
      { method: "POST", body: JSON.stringify({ pin }) }
    );
    toast(`The printer '${result.printer_name}' is installed.`, "ok");
    await refresh();
  } catch (e) {
    toast(e.message, "bad");
  }
}

async function uninstall(server, profile) {
  // The printer is taken away for good, so the person is asked first. The question is
  // asked in the window of the program, and not with the window of the browser, because
  // the window of the browser says the name of the page and not the name of the printer.
  const sure = await confirmDialog(
    "Take the printer away",
    `The printer of '${profile.name}' is taken away. The documents that are waiting for it are left alone. Is that what you want?`,
    "Take away"
  );
  if (!sure) return;

  try {
    await call(
      `/profiles/${encodeURIComponent(server)}/${encodeURIComponent(profile.id)}/remove`,
      { method: "POST" }
    );
    toast(`The printer of '${profile.name}' is taken away.`, "ok");
    await refresh();
  } catch (e) {
    toast(e.message, "bad");
  }
}

// ---------------------------------------------------------------------------
// The printers that are installed
// ---------------------------------------------------------------------------

async function loadInstalled() {
  const box = document.getElementById("installed");
  let body;
  try {
    body = await call("/installed");
  } catch (e) {
    box.textContent = "";
    box.appendChild(el("p", "empty", `The list of the printers cannot be read: ${e.message}`));
    return;
  }
  state.installed = body.printers || [];
  box.textContent = "";

  if (state.installed.length === 0) {
    box.appendChild(el("p", "empty", "There is no printer of rusty-printer on this machine yet."));
    return;
  }

  for (const printer of state.installed) {
    const card = el("div", "card");
    card.dataset.profileId = printer.profile_id;
    card.appendChild(el("h3", null, printer.profile_name));
    card.appendChild(el("div", "printer", printer.printer_name));

    // The line of the documents that are waiting here to be sent. It stays out of the way
    // until there is something to say.
    const waitingLine = el("div", "waiting-line");
    waitingLine.hidden = true;
    card.appendChild(waitingLine);

    const tags = el("div", "tags");
    tags.appendChild(el("span", "tag ok", "installed"));
    card.appendChild(tags);

    // The line of the profile on the server is asked for, and it says how many documents
    // are waiting and whether the profile is turned off there.
    const line = el("div", "printer queue-line");
    line.textContent = "reading the line on the server...";
    card.appendChild(line);

    loadQueue(printer.profile_id, line, card);

    const actions = el("div", "actions");
    const props = el("button", "btn small primary", "Print properties");
    props.addEventListener("click", () => openPrintProperties(printer.profile_id));
    actions.appendChild(props);

    const windowsProps = el("button", "btn small", "Windows properties");
    windowsProps.addEventListener("click", async () => {
      try {
        await call(
          `/installed/${encodeURIComponent(printer.profile_id)}/properties`,
          { method: "POST" }
        );
        toast("The settings of the printer are open.");
      } catch (e) {
        toast(e.message, "bad");
      }
    });
    actions.appendChild(windowsProps);

    const remove = el("button", "btn small danger", "Uninstall");
    remove.addEventListener("click", async () => {
      // The printer is taken away for good, so the person is asked first.
      const sure = await confirmDialog(
        "Take the printer away",
        `The printer '${printer.printer_name}' is taken away. The documents that are waiting for it are left alone. Is that what you want?`,
        "Take away"
      );
      if (!sure) return;

      try {
        // The route does not ask for the name of the server: a printer that is installed
        // belongs to one profile, and the profile is enough to find it.
        await call(`/installed/${encodeURIComponent(printer.profile_id)}/remove`, {
          method: "POST",
        });
        toast(`The printer '${printer.printer_name}' is taken away.`, "ok");
        await refresh();
      } catch (e) {
        toast("The printer cannot be taken away.", "bad");
      }
    });
    actions.appendChild(remove);

    card.appendChild(actions);
    box.appendChild(card);
  }
}

// Ask the server for the line of an installed profile, and show it.
async function loadQueue(profileId, line, card) {
  try {
    const queue = await call(`/installed/${encodeURIComponent(profileId)}/queue`);
    const waiting = queue.waiting || 0;
    line.textContent = waiting === 0
      ? "nothing is waiting on the server"
      : `${waiting} document(s) waiting on the server`;

    const tags = card.querySelector(".tags");
    if (queue.enabled === false) {
      const off = el("span", "tag bad", "turned off on the server");
      tags.appendChild(off);
      line.classList.add("bad");
      line.textContent = "this profile is turned off on the server. It cannot be used to print until the admin of the server turns it on.";
    }
  } catch (e) {
    line.textContent = "the server cannot be reached, so the line is not known";
    line.classList.add("bad");
  }
}

async function openPrintProperties(profileId) {
  const printer = state.installed.find((entry) => entry.profile_id === profileId);
  if (!printer) {
    toast("The installed profile is no longer available.", "bad");
    return;
  }
  state.settingsProfileId = profileId;
  document.getElementById("settings-title").textContent = "Print properties";
  document.getElementById("settings-profile").textContent =
    `${printer.profile_name} — ${printer.printer_name}`;
  const message = document.getElementById("settings-message");
  message.hidden = true;
  message.textContent = "";
  document.getElementById("settings-back").hidden = false;
  document.getElementById("settings-save").disabled = true;

  try {
    const result = await call(`/installed/${encodeURIComponent(profileId)}/options`);
    const options = result.options;
    document.getElementById("settings-copies").value = options.copies;
    document.getElementById("settings-pages").value = options.pages || "all";
    document.getElementById("settings-sides").value = options.sides;
    document.getElementById("settings-color").value = options.color;
    document.getElementById("settings-media").value = options.media;
    document.getElementById("settings-orientation").value = options.orientation;
    document.getElementById("settings-save").disabled = false;
  } catch (e) {
    message.hidden = false;
    message.className = "message bad";
    message.textContent = `The saved print properties cannot be read: ${e.message}`;
  }
}

function closePrintProperties() {
  document.getElementById("settings-back").hidden = true;
  state.settingsProfileId = null;
}

async function savePrintProperties(event) {
  event.preventDefault();
  const profileId = state.settingsProfileId;
  if (!profileId) return;
  const options = {
    copies: Number(document.getElementById("settings-copies").value),
    pages: document.getElementById("settings-pages").value,
    sides: document.getElementById("settings-sides").value,
    color: document.getElementById("settings-color").value,
    media: document.getElementById("settings-media").value,
    orientation: document.getElementById("settings-orientation").value,
  };
  const button = document.getElementById("settings-save");
  button.disabled = true;
  try {
    await call(`/installed/${encodeURIComponent(profileId)}/options`, {
      method: "PUT",
      body: JSON.stringify(options),
    });
    closePrintProperties();
    toast("Print properties saved for this profile.", "ok");
  } catch (e) {
    const message = document.getElementById("settings-message");
    message.hidden = false;
    message.className = "message bad";
    message.textContent = e.message;
  } finally {
    button.disabled = false;
  }
}

function profileIdFromTrayUrl() {
  const encoded = new URLSearchParams(window.location.search).get("profile");
  if (!encoded || !/^(?:[0-9a-f]{2})+$/i.test(encoded)) return null;
  const bytes = new Uint8Array(encoded.match(/.{2}/g).map((part) => parseInt(part, 16)));
  return new TextDecoder().decode(bytes);
}

function openTrayProfileProperties() {
  const profileId = profileIdFromTrayUrl();
  if (!profileId) return;
  window.history.replaceState(null, "", window.location.pathname);
  openPrintProperties(profileId);
}

// ---------------------------------------------------------------------------
// The modal
// ---------------------------------------------------------------------------

// The window of the program.
//
// There is one window, and it does two things: it asks for a PIN, and it asks a question.
// Which one it is, is said by `state.modal.mode`.
//
// The handlers are bound once, when the page comes up. They are not bound again for every
// question, because a button that has a handler from before and a handler from now fires
// twice, and the person uninstalls a printer that was already gone.

function showModal(mode, title, text, options = {}) {
  state.modal = {
    mode,
    onOk: options.onOk || null,
    resolve: options.resolve || null,
  };
  document.getElementById("modal-title").textContent = title;
  document.getElementById("modal-text").textContent = text;
  document.getElementById("modal-pin-field").hidden = mode !== "pin";
  document.getElementById("modal-pin").value = "";
  document.getElementById("modal-ok").textContent = options.okLabel || "Install";
  document.getElementById("modal-cancel").textContent = options.cancelLabel || "Cancel";
  document.getElementById("modal-back").hidden = false;
  if (mode === "pin") {
    document.getElementById("modal-pin").focus();
  } else {
    document.getElementById("modal-ok").focus();
  }
}

function closeModal() {
  document.getElementById("modal-back").hidden = true;
  state.modal = null;
}

// Ask for the PIN of a profile, and call back with it.
function openModal(title, text, withPin, onOk) {
  showModal("pin", title, text, { onOk });
}

// A question with a yes and a no.
//
// The answer is a promise, and it is true when the person says yes. The person can also
// walk away by clicking outside of the window, and then the answer is no.
function confirmDialog(title, text, okLabel) {
  return new Promise((resolve) => {
    showModal("confirm", title, text, {
      okLabel,
      cancelLabel: "Keep it",
      resolve,
    });
  });
}

document.getElementById("modal-cancel").addEventListener("click", () => {
  const modal = state.modal;
  closeModal();
  if (modal && modal.mode === "confirm" && modal.resolve) {
    modal.resolve(false);
  }
});
document.getElementById("modal-back").addEventListener("click", (event) => {
  if (event.target.id !== "modal-back") return;
  const modal = state.modal;
  closeModal();
  if (modal && modal.mode === "confirm" && modal.resolve) {
    modal.resolve(false);
  }
});
document.getElementById("modal-ok").addEventListener("click", async () => {
  const modal = state.modal;
  if (!modal) return;
  if (modal.mode === "confirm") {
    closeModal();
    if (modal.resolve) modal.resolve(true);
    return;
  }
  const pin = document.getElementById("modal-pin").value;
  const callback = modal.onOk;
  closeModal();
  if (callback) await callback(pin);
});
document.getElementById("settings-cancel").addEventListener("click", closePrintProperties);
document.getElementById("settings-back").addEventListener("click", (event) => {
  if (event.target.id === "settings-back") closePrintProperties();
});
document.getElementById("settings-form").addEventListener("submit", savePrintProperties);

// ---------------------------------------------------------------------------
// The start
// ---------------------------------------------------------------------------

// The documents that are waiting to be sent to the servers.
//
// The person wants to know that a document that was printed is on its way, and not lost.
async function loadWaiting() {
  let body;
  try {
    body = await call("/waiting");
  } catch (e) {
    return;
  }
  const waiting = body.waiting || [];
  for (const item of waiting) {
    const card = findPrinterCard(item.profile_id);
    if (!card) continue;
    const line = card.querySelector(".waiting-line");
    if (!line) continue;
    line.hidden = false;
    line.className = "waiting-line warn";
    line.textContent =
      `${item.waiting} document(s) are waiting here to be sent to the server`;
  }
}

// The card of an installed printer, found by the profile it belongs to.
function findPrinterCard(profileId) {
  const cards = document.querySelectorAll("#installed .card");
  for (const card of cards) {
    if (card.dataset.profileId === profileId) return card;
  }
  return null;
}

async function refresh() {
  // Every part is called on its own, and every part has its own answer. When one of them
  // fails, the others still show what they have, and the part that failed says what is
  // wrong. Before, one failure stopped everything, and the page looked empty.
  await Promise.all([loadSystem(), loadServers(), loadInstalled()]);
  await loadWaiting();
}

document.getElementById("btn-refresh").addEventListener("click", refresh);
initTheme();
document.getElementById("scan-form").addEventListener("submit", (event) => {
  event.preventDefault();
  doScan();
});

refresh().then(openTrayProfileProperties);
