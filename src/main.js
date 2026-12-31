// The organizer window. It asks the Rust side for data (`invoke`) and draws it.
// All text is inserted with textContent, never as HTML.

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);
let settings = null;
let lastOverview = null;
let timer = null;
let currentId = null; // the session on screen in Claude right now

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
  li.dataset.desktopId = s.desktopId || "";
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
  if (s.movedByHand && s.group !== "removed") bits.push("moved by you");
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
  const moreBtn = el("button", "", "⋯");
  moreBtn.title = "Move to Recent or Archive";
  moreBtn.addEventListener("click", (e) => {
    e.stopPropagation();
    const r = moreBtn.getBoundingClientRect();
    openRowMenu(s, r.right, r.bottom);
  });
  actions.append(folderBtn, newBtn, moreBtn);
  li.appendChild(actions);

  li.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    openRowMenu(s, e.clientX, e.clientY);
  });

  li.addEventListener("click", () => {
    if (s.desktopId) {
      currentId = s.desktopId;
      markCurrent();
    }
    invoke("open_session", {
      desktopId: s.desktopId,
      cliId: s.cliId,
      folder: s.folder,
    }).catch(showError);
  });
  return li;
}

// ---------- move-to menu ----------

const menu = $("row-menu");

function closeRowMenu() {
  menu.hidden = true;
}

// Removing covers every run of a scheduled task, so it's saved under the task.
function removalKey(s) {
  return s.scheduledTask ? `task:${s.scheduledTask}` : s.key;
}

async function moveSession(s, group) {
  closeRowMenu();
  const key = group === "removed" || s.group === "removed" ? removalKey(s) : s.key;
  try {
    await invoke("move_session", { key, group });
    await refresh();
  } catch (err) {
    showError(String(err));
  }
}

function openRowMenu(s, x, y) {
  menu.replaceChildren();
  const add = (label, group) => {
    const b = el("button", "", label);
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      moveSession(s, group);
    });
    menu.appendChild(b);
  };
  if (s.group === "removed") {
    add("Show again", null);
    menu.appendChild(el("div", "menu-note", "Puts it back in the list."));
  } else {
    // A move only pushes a session down; it comes back on its own when you use it again.
    if (s.group === "active") add("Move to Recent", "recent");
    if (s.group !== "archive") add("Move to Archive", "archive");
    if (s.movedByHand) add("Back to automatic", null);
    menu.appendChild(el("div", "menu-note", "Moves back to Active when you use it again."));
    const remove = el("button", "danger", s.scheduledTask ? "Remove all runs from list" : "Remove from list");
    remove.addEventListener("click", (e) => {
      e.stopPropagation();
      moveSession(s, "removed");
    });
    menu.appendChild(remove);
    menu.appendChild(
      el("div", "menu-note", s.scheduledTask
        ? "Hides this scheduled task here, including future runs. Nothing is deleted."
        : "Hides it here only. Nothing is deleted."),
    );
  }
  menu.hidden = false;
  const w = menu.offsetWidth, h = menu.offsetHeight;
  menu.style.left = `${Math.max(4, Math.min(x - w, window.innerWidth - w - 4))}px`;
  menu.style.top = `${Math.max(4, Math.min(y, window.innerHeight - h - 4))}px`;
}

document.addEventListener("click", (e) => {
  if (!menu.contains(e.target)) closeRowMenu();
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") closeRowMenu();
});

function render() {
  const o = lastOverview;
  if (!o) return;
  const filter = $("search").value.trim().toLowerCase();
  const matches = (s) =>
    !filter || s.title.toLowerCase().includes(filter) || s.folder.toLowerCase().includes(filter);

  for (const group of ["active", "recent", "archive", "removed"]) {
    const list = $(`list-${group}`);
    list.replaceChildren();
    const items = o.sessions.filter((s) => s.group === group && matches(s));
    $(`count-${group}`).textContent = items.length ? String(items.length) : "";
    if (!items.length) list.appendChild(el("li", "empty", "Nothing here"));
    for (const s of items) list.appendChild(sessionRow(s));
  }
  markCurrent();

  drawScheduled(filter);

  $("removed-details").hidden = !o.sessions.some((s) => s.group === "removed");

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

// ---------- scheduled tasks ----------

const TASKS_SHOWN = 6; // the rest wait behind "Show all"
let allTasks = false;

/** "Today 9:07 PM", "Tomorrow 1:00 AM", "Mon 8:00 AM", "Jan 15", "Apr 3, 2027". */
function runLabel(ms) {
  const day = new Date(ms);
  const time = day.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  const midnight = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const days = Math.round((midnight(day) - midnight(new Date())) / 86400000);
  if (days === 0) return `Today ${time}`;
  if (days === 1) return `Tomorrow ${time}`;
  if (days === -1) return `Yesterday ${time}`;
  if (days > 1 && days < 7) return `${day.toLocaleDateString([], { weekday: "short" })} ${time}`;
  const sameYear = day.getFullYear() === new Date().getFullYear();
  return day.toLocaleDateString([], { month: "short", day: "numeric", ...(sameYear ? {} : { year: "numeric" }) });
}

function scheduledRow(t) {
  let when = "Next run unknown";
  if (t.running) when = "Running now";
  else if (t.paused) when = "Paused";
  else if (t.nextRunMs) when = t.nextRunMs <= Date.now() ? "Due now" : runLabel(t.nextRunMs);

  const canOpen = !!(t.desktopId || t.cliId);
  const li = el("li", `${t.running ? "running" : ""} ${t.paused ? "paused" : ""} ${canOpen ? "" : "no-run"}`);
  li.title = [
    t.title,
    t.folder,
    t.repeats,
    t.nextRunMs ? `Next: ${new Date(t.nextRunMs).toLocaleString()} (Claude may start it a few minutes later)` : when,
    t.lastRunMs ? `Last ran: ${new Date(t.lastRunMs).toLocaleString()}` : "Hasn't run yet",
    canOpen ? "Click to open its last run" : "",
  ].filter(Boolean).join("\n");
  li.appendChild(el("div", "title", t.title));
  const sub = el("div", "sub");
  sub.append(el("span", "next", when), ` · ${t.repeats}`);
  li.appendChild(sub);
  if (canOpen) li.addEventListener("click", () =>
    invoke("open_session", { desktopId: t.desktopId, cliId: t.cliId, folder: t.folder }).catch(showError));
  return li;
}

function drawScheduled(filter) {
  const all = lastOverview.scheduledTasks || [];
  const tasks = all.filter((t) =>
    !filter || t.title.toLowerCase().includes(filter) || t.folder.toLowerCase().includes(filter));
  $("scheduled").hidden = !tasks.length;
  $("scheduled-count").textContent = String(tasks.length);
  const cut = !allTasks && !filter && tasks.length > TASKS_SHOWN;
  $("scheduled-list").replaceChildren(...(cut ? tasks.slice(0, TASKS_SHOWN) : tasks).map(scheduledRow));
  $("scheduled-more").hidden = !!filter || tasks.length <= TASKS_SHOWN;
  $("scheduled-more").textContent = cut ? `Show all ${tasks.length}` : "Show fewer";
}

$("scheduled-more").addEventListener("click", () => {
  allTasks = !allTasks;
  render();
});
$("scheduled").open = localStorage.getItem("scheduledOpen") !== "0";
$("scheduled").addEventListener("toggle", () =>
  localStorage.setItem("scheduledOpen", $("scheduled").open ? "1" : "0"));

async function refresh() {
  try {
    lastOverview = await invoke("get_overview");
    render();
  } catch (err) {
    showError(`Could not read Claude's data: ${err}`);
  }
}

// ---------- "you're here" ring ----------

// Puts the ring on the row for the session open in Claude. Only touches that
// mark, so it's safe to run every couple of seconds.
function markCurrent() {
  for (const li of document.querySelectorAll("li.session")) {
    const here = !!currentId && li.dataset.desktopId === currentId;
    li.classList.toggle("current", here);
    const tag = li.querySelector(".here");
    if (here && !tag) li.querySelector(".info").after(el("span", "here", "you're here"));
    if (!here && tag) tag.remove();
  }
}

async function checkCurrent() {
  if (document.hidden) return;
  try {
    const id = await invoke("current_session");
    if (id !== currentId) {
      currentId = id;
      markCurrent();
    }
  } catch {
    // Not worth an error message; the ring just stays where it was.
  }
}
setInterval(checkCurrent, 2000);

function startTimer() {
  clearInterval(timer);
  timer = setInterval(refresh, settings.refreshMinutes * 60 * 1000);
}

// ---------- settings ----------

function fillSettingsForm() {
  for (const key of ["cutoffDays", "refreshMinutes", "reminderDays"]) $(key).value = settings[key];
  for (const key of ["showScheduledRuns", "showArchivedInClaude", "maximizeClaudeOnDock"]) $(key).checked = settings[key];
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
    maximizeClaudeOnDock: $("maximizeClaudeOnDock").checked,
  };
  try {
    settings = await invoke("save_settings", { settings: { ...settings, ...next } });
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

// Remember whether the Recent and Archive sections are open.
for (const [id, key, openByDefault] of [
  ["recent-details", "recentOpen", true],
  ["archive-details", "archiveOpen", false],
  ["removed-details", "removedOpen", false],
]) {
  const section = $(id);
  const saved = localStorage.getItem(key);
  section.open = saved === null ? openByDefault : saved === "1";
  section.addEventListener("toggle", () => localStorage.setItem(key, section.open ? "1" : "0"));
}

// ---------- docking ----------

// When docked, the window's top-right corner sits right next to Claude, so
// there are no undock/hide buttons up there to hit by accident: they live in
// the settings panel and the tray menu instead.
function showDockState() {
  const docked = settings.docked;
  $("dock").hidden = docked;
  $("dock-toggle").textContent = docked ? "Undock" : "Dock to left edge";
  $("hide").hidden = !docked;
  document.body.classList.toggle("docked", docked);
}

async function setDocked(docked) {
  try {
    settings.docked = await invoke("set_docked", { docked });
  } catch (err) {
    showError(String(err));
  }
  showDockState();
}

$("dock").addEventListener("click", () => setDocked(true));
$("dock-toggle").addEventListener("click", () => {
  $("settings").hidden = true;
  setDocked(!settings.docked);
});
$("hide").addEventListener("click", () => invoke("hide_window"));

// Docking changed from the tray menu.
listen("dock-changed", (event) => {
  settings.docked = event.payload;
  showDockState();
});

// Refresh when the window comes back into view, so it's never stale when you look.
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) refresh();
});
// Wait a moment first: clicking a row is often what brings the window into
// focus, and rebuilding the list mid-click would swallow that click.
window.addEventListener("focus", () => setTimeout(refresh, 600));

(async () => {
  try {
    settings = await invoke("get_settings");
  } catch (err) {
    showError(String(err));
    return;
  }
  showDockState();
  startTimer();
  await checkCurrent();
  refresh();
})();
