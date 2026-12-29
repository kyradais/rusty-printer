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
};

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
    card.appendChild(el("h3", null, printer.profile_name));
    card.appendChild(el("div", "printer", printer.printer_name));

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
    const props = el("button", "btn small", "Properties");
    props.addEventListener("click", async () => {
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
    actions.appendChild(props);

    const remove = el("button", "btn small danger", "Uninstall");
    remove.addEventListener("click", async () => {
      try {
        await call(
          `/profiles/${encodeURIComponent("")}/${encodeURIComponent(printer.profile_id)}/remove`,
          { method: "POST" }
        );
      } catch (e) {
        // The route wants the name of the server too, so the servers are looked at.
        for (const server of state.servers) {
          try {
            await call(
              `/profiles/${encodeURIComponent(server.name)}/${encodeURIComponent(printer.profile_id)}/remove`,
              { method: "POST" }
            );
            toast(`The printer '${printer.printer_name}' is taken away.`, "ok");
            await refresh();
            return;
          } catch (e2) {
            // The next server is tried.
          }
        }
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

// ---------------------------------------------------------------------------
// The modal
// ---------------------------------------------------------------------------

function openModal(title, text, withPin, onOk) {
  state.modal = { onOk };
  document.getElementById("modal-title").textContent = title;
  document.getElementById("modal-text").textContent = text;
  document.getElementById("modal-pin-field").hidden = !withPin;
  document.getElementById("modal-pin").value = "";
  document.getElementById("modal-back").hidden = false;
  if (withPin) document.getElementById("modal-pin").focus();
}

function closeModal() {
  document.getElementById("modal-back").hidden = true;
  state.modal = null;
}

document.getElementById("modal-cancel").addEventListener("click", closeModal);
document.getElementById("modal-back").addEventListener("click", (event) => {
  if (event.target.id === "modal-back") closeModal();
});
document.getElementById("modal-ok").addEventListener("click", async () => {
  if (!state.modal) return;
  const pin = document.getElementById("modal-pin").value;
  const callback = state.modal.onOk;
  closeModal();
  await callback(pin);
});

// ---------------------------------------------------------------------------
// The start
// ---------------------------------------------------------------------------

async function refresh() {
  // Every part is called on its own, and every part has its own answer. When one of them
  // fails, the others still show what they have, and the part that failed says what is
  // wrong. Before, one failure stopped everything, and the page looked empty.
  await Promise.all([loadSystem(), loadServers(), loadInstalled()]);
}

document.getElementById("btn-refresh").addEventListener("click", refresh);
document.getElementById("scan-form").addEventListener("submit", (event) => {
  event.preventDefault();
  doScan();
});

refresh();
