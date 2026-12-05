// The organizer window. It asks the Rust side for data (`invoke`) and draws it.
// All text is inserted with textContent, never as HTML.

const { invoke } = window.__TAURI__.core;

const $ = (id) => document.getElementById(id);
let settings = null;
let lastOverview = null;
let timer = null;

// ---------- small helpers ----------

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function folderName(path) {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] || path;
}

function timeAgo(ms) {
  const mins = Math.round((Date.now() - ms) / 60000);
  if (mins < 1) return "just now";
  if (mins < 60) return `${mins} min ago`;
  const hours = Math.round(mins / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.round(hours / 24);
  return days === 1 ? "yesterday" : `${days} days ago`;
}

function whenLabel(r) {
  if (r.daysUntil < 0) return r.daysUntil === -1 ? "1 day late" : `${-r.daysUntil} days late`;
  if (r.daysUntil === 0) return "Today";
  if (r.daysUntil === 1) return "Tomorrow";
  return r.date.slice(5); // MM-DD
}

function showError(message) {
  $("status").textContent = "";
  $("status").appendChild(el("span", "error", message));
}

// ---------- drawing ----------

function sessionRow(s) {
  const li = el("li", "session");
  li.title = `${s.title}\n${s.folder}\nLast used: ${new Date(s.lastActiveMs).toLocaleString()}`;

  const dot = el("span", "dot");
  if (s.openNow) dot.classList.add("open");
  if (s.busy) dot.classList.add("busy");
  dot.title = s.busy ? "Claude is working" : s.openNow ? "Open now" : "";
  li.appendChild(dot);

  const info = el("div", "info");
  info.appendChild(el("div", "title", s.title));
  const bits = [folderName(s.folder), timeAgo(s.lastActiveMs)];
  if (s.scheduledTask) {
    const runs = s.olderRuns === 1 ? "1 earlier run" : `${s.olderRuns} earlier runs`;
    bits.push(s.olderRuns ? `scheduled · ${runs}` : "scheduled");
  }
  if (s.source === "terminal") bits.push("terminal");
  if (s.archivedInClaude) bits.push("archived in Claude");
  info.appendChild(el("div", "sub", bits.join(" · ")));
  li.appendChild(info);

  const due = s.reminders.filter((r) => r.status !== "later");
  if (due.length) {
    const badge = el("span", "badge", String(due.length));
    badge.title = due.map((r) => `${r.date}  ${r.text}`).join("\n");
    li.appendChild(badge);
  } else if (s.reminders.length) {
    const badge = el("span", "badge later", String(s.reminders.length));
    badge.title = "Upcoming:\n" + s.reminders.map((r) => `${r.date}  ${r.text}`).join("\n");
    li.appendChild(badge);
  }

  const actions = el("div", "actions");
  const folderBtn = el("button", "", "📁");
  folderBtn.title = "Open folder in File Explorer";
  folderBtn.addEventListener("click", (e) => {
    e.stopPropagation();
    invoke("open_folder", { folder: s.folder }).catch(showError);
  });
  const newBtn = el("button", "", "＋");
  newBtn.title = "Start a new Claude session in this folder";
  newBtn.addEventListener("click", (e) => {
    e.stopPropagation();
    invoke("new_session_in", { folder: s.folder }).catch(showError);
  });
  actions.append(folderBtn, newBtn);
  li.appendChild(actions);

  li.addEventListener("click", () => {
    invoke("open_session", {
      desktopId: s.desktopId,
      cliId: s.cliId,
      folder: s.folder,
    }).catch(showError);
  });
  return li;
}

function render() {
  const o = lastOverview;
  if (!o) return;
  const filter = $("search").value.trim().toLowerCase();
  const matches = (s) =>
    !filter || s.title.toLowerCase().includes(filter) || s.folder.toLowerCase().includes(filter);

  for (const group of ["active", "recent", "archive"]) {
    const list = $(`list-${group}`);
    list.replaceChildren();
    const items = o.sessions.filter((s) => s.group === group && matches(s));
    $(`count-${group}`).textContent = items.length ? String(items.length) : "";
    if (!items.length) list.appendChild(el("li", "empty", "Nothing here"));
    for (const s of items) list.appendChild(sessionRow(s));
  }

  const rl = $("reminder-list");
  rl.replaceChildren();
  $("reminders").hidden = o.dueReminders.length === 0;
  for (const r of o.dueReminders) {
    const li = el("li", r.status);
    li.title = r.folder;
    li.appendChild(el("span", "when", whenLabel(r)));
    const body = el("span", "", r.text + " ");
    body.appendChild(el("span", "where", folderName(r.folder)));
    li.appendChild(body);
    li.addEventListener("click", () => invoke("open_folder", { folder: r.folder }).catch(showError));
    rl.appendChild(li);
  }

  $("status").textContent =
    `Updated ${new Date(o.generatedAtMs).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}` +
    ` · ${o.sessions.length} sessions · refreshes every ${settings.refreshMinutes} min`;
  $("warnings").textContent = o.warnings.join(" ");
}

async function refresh() {
  try {
    lastOverview = await invoke("get_overview");
    render();
  } catch (err) {
    showError(`Could not read Claude's data: ${err}`);
  }
}

function startTimer() {
  clearInterval(timer);
  timer = setInterval(refresh, settings.refreshMinutes * 60 * 1000);
}

// ---------- settings ----------

function fillSettingsForm() {
  for (const key of ["cutoffDays", "refreshMinutes", "reminderDays"]) $(key).value = settings[key];
  for (const key of ["showScheduledRuns", "showArchivedInClaude"]) $(key).checked = settings[key];
}

$("settings-toggle").addEventListener("click", () => {
  fillSettingsForm();
  $("settings").hidden = !$("settings").hidden;
});
$("settings-cancel").addEventListener("click", () => ($("settings").hidden = true));
$("settings").addEventListener("submit", async (e) => {
  e.preventDefault();
  const next = {
    cutoffDays: Number($("cutoffDays").value) || 3,
    refreshMinutes: Number($("refreshMinutes").value) || 5,
    reminderDays: Number($("reminderDays").value) || 0,
    showScheduledRuns: $("showScheduledRuns").checked,
    showArchivedInClaude: $("showArchivedInClaude").checked,
  };
  try {
    settings = await invoke("save_settings", { settings: next });
    $("settings").hidden = true;
    startTimer();
    refresh();
  } catch (err) {
    showError(String(err));
  }
});

// ---------- start ----------

$("search").addEventListener("input", render);
$("refresh").addEventListener("click", refresh);

// Remember whether the Archive section is open.
const archive = $("archive-details");
archive.open = localStorage.getItem("archiveOpen") === "1";
archive.addEventListener("toggle", () => localStorage.setItem("archiveOpen", archive.open ? "1" : "0"));

// Refresh when the window comes back into view, so it's never stale when you look.
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) refresh();
});
window.addEventListener("focus", refresh);

(async () => {
  try {
    settings = await invoke("get_settings");
  } catch (err) {
    showError(String(err));
    return;
  }
  startTimer();
  refresh();
})();
