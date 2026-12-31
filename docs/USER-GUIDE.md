# FolderHelper: User Guide

This guide explains what FolderHelper does, how to set it up the way it's meant to be used (docked beside Claude), and what to do if something stops working.

*FolderHelper is an independent project. It is not made by, affiliated with, or endorsed by Anthropic. Claude and Claude Code are trademarks of Anthropic. Free to use under the [PolyForm Shield License](../LICENSE.md).*

> **Important: this app depends on Claude's own files and links.**
> FolderHelper reads files that the Claude desktop app and Claude Code write on your computer, and it opens sessions using links the Claude app understands. None of this is an official, documented interface from Anthropic. **An update to Claude or Claude Code can change those files or links and break parts of FolderHelper without warning.** We are actively maintaining it and will release updates when that happens. See [When Claude updates break something](#when-claude-updates-break-something).

---

## Contents

1. [What it does](#what-it-does)
2. [What you need](#what-you-need)
3. [Installing](#installing)
4. [The recommended setup: docked beside Claude](#the-recommended-setup-docked-beside-claude)
5. [Start it automatically with Windows](#start-it-automatically-with-windows)
6. [Reading the list](#reading-the-list)
7. [Things you can do with a session](#things-you-can-do-with-a-session)
8. [Reminders](#reminders)
9. [Settings](#settings)
10. [The tray icon](#the-tray-icon)
11. [Privacy: what it reads and never touches](#privacy-what-it-reads-and-never-touches)
12. [FolderHelper Pro](#folderhelper-pro)
13. [Troubleshooting](#troubleshooting)
14. [When Claude updates break something](#when-claude-updates-break-something)
15. [Uninstalling](#uninstalling)

---

## What it does

If you use Claude Code a lot, its sidebar fills up with sessions and it gets hard to see what you're working on. FolderHelper is a slim window that sorts every Claude Code session on your computer into three groups:

| Group | What goes in it |
| --- | --- |
| **Active** (green) | Sessions you used today, or that are open in Claude right now |
| **Recent** | Sessions used within the last few days (3 by default) |
| **Archive** | Everything older. Folded away until you click it. |

Click any session to jump straight to it in Claude. The session you're looking at in Claude gets an **orange ring** with a **"you're here"** tag, so you never lose your place.

"Archive" is only a label inside FolderHelper. It never moves, renames or deletes anything, in Claude or in your project folders.

---

## What you need

- **Windows 10 or 11.** Mac and Linux are planned but not supported yet.
- **The Claude desktop app**, with Claude Code sessions in its **Code** tab. Sessions you only ran in a terminal (the `claude` command) also show up, but clicking them is less reliable (see [Troubleshooting](#troubleshooting)).
- To build it yourself: [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) (LTS version).

---

## Installing

### Option A: use the installer

Go to this repository's **[Releases](../../releases/latest)** page, download **`FolderHelper_…_x64-setup.exe`** from the newest release, and double-click it.

- It installs for your Windows account only, so it doesn't need administrator rights.
- Windows may show **"Windows protected your PC"**, because the app isn't code-signed yet. Click **More info**, then **Run anyway**.
- Afterwards you'll find **FolderHelper** in the Start menu.

### Option B: build it from the code

1. Install [Rust](https://rustup.rs) and [Node.js](https://nodejs.org). Close and reopen PowerShell afterwards.
2. Download this repository (green **Code** button → **Download ZIP**, then unzip it), or `git clone` it.
3. Open PowerShell in that folder and run:

   ```powershell
   npm install
   ```

   ```powershell
   npm run build
   ```

   The first build takes several minutes.
4. Run the installer it makes: `src-tauri\target\release\bundle\nsis\FolderHelper_0.1.0_x64-setup.exe`

---

## The recommended setup: docked beside Claude

FolderHelper is designed to sit on the left edge of your screen, where Claude's own sidebar normally is, and stay there while you work in Claude.

1. **Open Claude** and go to the **Code** tab.
2. **Hide Claude's own sidebar:** press **Ctrl+B** inside Claude. (Press it again any time to bring it back.)
3. **Open FolderHelper** from the Start menu.
4. **Dock it:** click the **⇤** button at the top right of FolderHelper.

What happens:

- FolderHelper moves to the left edge of the screen, full height.
- Windows reserves that strip of the screen for it, the same way it does for the taskbar, so other windows can't cover it.
- **Claude is maximized automatically** to fill the rest of the screen. You can type in Claude and FolderHelper stays visible next to it.

Adjusting it:

- **Make it wider or narrower:** drag FolderHelper's right edge. It remembers the width.
- **Undock or hide it:** ⚙ **Settings** → **Docking**, or right-click the tray icon. These buttons are deliberately kept away from the top-right corner, because when docked that corner sits right next to Claude's own buttons and it was too easy to click by accident.
- **It remembers:** if it was docked when you closed it, it docks again next time it starts.
- **It stays put:** if Windows moves it out of its strip (after sleep, a restart, or plugging in another screen), it snaps straight back at your width.
- **Everything is also in the tray icon:** right-click it to dock, undock, show or quit. See [The tray icon](#the-tray-icon).
- **Don't want Claude maximized?** Untick *"When docking, make Claude fill the rest of the screen"* in ⚙ Settings.

---

## Start it automatically with Windows

The installer doesn't do this for you (yet). To have FolderHelper open and dock itself every time you sign in:

1. Press **Windows key + R**, type `shell:startup` and press Enter. A folder opens.
2. Open the Start menu, find **FolderHelper**, right-click it → **More** → **Open file location**.
3. Hold **Ctrl+Shift** and drag the **FolderHelper** shortcut into the Startup folder from step 1. (That makes a shortcut there instead of moving it.)

To stop it starting automatically: **Task Manager** → **Startup apps** → right-click **FolderHelper** → **Disable**.

---

## Reading the list

Each row is one Claude Code session:

```
●  Session title                         [2]
   folder name · 5 min ago · scheduled · moved by you
```

| You see | It means |
| --- | --- |
| **Orange ring + "you're here"** | The session on screen in Claude right now. It follows you within about 2 seconds when you switch sessions inside Claude. |
| **Green dot** | The session is open (running) right now |
| **Pulsing dot** | Claude is busy working on a reply in that session |
| **Red number badge** | That project has reminders that are due or overdue. Hover to read them. |
| **Grey number badge** | That project has reminders, but none due yet |
| **"scheduled · 3 earlier runs"** | A scheduled task. Each run makes a new session, so only the newest run is shown. |
| **"terminal"** | A session that was only run in a terminal, not in the desktop app |
| **"moved by you"** | You moved it down to Recent or Archive yourself (see below) |
| **"archived in Claude"** | You archived it in Claude's own sidebar (hidden unless you turn it on in Settings) |

- **Filter box** at the top: type part of a title or folder name.
- **Recent** and **Archive** fold away: click their headings. FolderHelper remembers which are open.
- **⟳** refreshes now. It also refreshes on its own every 5 minutes, and whenever you bring the window back.
- Hover a row to see its full title, folder path and the exact time it was last used.

---

## Things you can do with a session

| Action | How |
| --- | --- |
| **Open it in Claude** | Click the row |
| **Open its project folder** in File Explorer | Hover the row → 📁 |
| **Start a new Claude session** in the same folder | Hover the row → ＋ |
| **Move it to Recent or Archive** | Hover the row → ⋯ (or right-click the row) → **Move to Recent** / **Move to Archive** |
| **Undo a move** | ⋯ → **Back to automatic** |
| **Remove it from the list** (one-off sessions, finished jobs) | ⋯ → **Remove from list** |
| **Bring a removed one back** | Open **Removed** at the bottom → right-click it → **Show again** |

About moving:

- A move only ever pushes a session *down* (Active → Recent → Archive). It's for clearing things you've finished with today.
- **A move lasts until you use that session again.** The moment you send it a new message, it goes back to Active on its own.
- Moves are saved in FolderHelper's own folder, never in Claude's files.

About removing:

- **Remove from list** hides a session in FolderHelper only. **Nothing is deleted**: the session is still in Claude, and your project folders and files are untouched.
- For a **scheduled task** (for example a nightly job started by a `.bat` file or Claude's scheduler) the option is **Remove all runs from list**. It hides every run of that task, including future ones, so it doesn't come back each morning.
- Removed sessions stay removed until you choose **Show again**. They're listed in a folded **Removed** section at the bottom, which only appears once you've removed something.

---

## Reminders

You can put dated reminders in any project folder, and they show up in FolderHelper.

1. In the project folder, create a plain text file called **`REMINDERS.md`**.
2. Add one reminder per line, starting with the date as **YEAR-MONTH-DAY**:

   ```
   2026-12-10 Send Etsy batch
   - 2026-12-12 Renew domain
   - [ ] 2026-12-15 Check the analytics
   - [x] 2026-12-01 Done items are hidden
   ```

   Lines can start with `- `, `* ` or a checkbox `- [ ]`. Tick an item with `- [x]` to hide it. Lines without a date at the start are ignored, so you can write notes in the same file. So are lines whose text starts with `STOPPED:`, which a scheduled task can use to log why it stopped.

Where they appear:

- Reminders that are **overdue, due today, or due soon** (3 days ahead by default) are listed at the top of FolderHelper. Click one to open its folder.
- A badge appears on the **most recent session** for that folder: red if something is due, grey if reminders exist but none are due yet.

---

## Scheduled tasks

The **Scheduled tasks** section lists the tasks set up in the Claude desktop app on this computer, soonest first.

- Each row shows **when it runs next** and **how often**. Claude may start it a few minutes later than the time shown.
- **Click a task** to open its last run. Hover to see when that was.
- The first 6 are shown; **Show all** lists the rest. Click the section's title to fold it away.
- One-time tasks disappear once they've run. Paused tasks are listed last.
- Tasks that run in the cloud aren't listed.

---

## Settings

Click **⚙** at the top of FolderHelper.

| Setting | Default | What it does |
| --- | --- | --- |
| Archive after … days idle | 3 | Sessions not used for longer than this go to Archive |
| Refresh every … minutes | 5 | How often the list updates on its own |
| Reminder is "due soon" … days ahead | 3 | How early reminders show up at the top |
| Show scheduled-task runs | on | Show sessions created by scheduled tasks |
| Show sessions archived in Claude | off | Also show sessions you archived in Claude's own sidebar |
| When docking, make Claude fill the rest of the screen | on | Maximize Claude next to the docked FolderHelper |

The **Docking** part of Settings has **Dock / Undock** and **Hide to tray**.

Settings are saved in `%APPDATA%\com.folderhelper.desktop\settings.json`.

---

## The tray icon

FolderHelper doesn't put a button on the taskbar while it's open. Instead it keeps an icon in the system tray (bottom right of the taskbar; you may need to click **^** to see it). This is how you reach it.

- **Click it** to show or hide FolderHelper.
- **Right-click it** for a menu:
  - **Show FolderHelper**: brings the window back (and docks it again if it was docked).
  - **Dock to left edge**: docks it, or fixes the docking if anything has gone wrong.
  - **Undock**: makes it a normal window you can move around.
  - **Quit**: closes FolderHelper completely.
  - In Pro, also **Morning summary**, which opens Today's summary.
- **Closing the window (X) only hides it to the tray.** Use **Quit** to really exit.
- **Tip:** to keep the icon always visible, drag it from the **^** pop-up onto the taskbar next to the clock.

---

## Privacy: what it reads and never touches

FolderHelper only **reads**. It never changes, moves or deletes Claude's files or your project folders, and it doesn't send anything over the internet.

| What it reads | Why |
| --- | --- |
| `%LOCALAPPDATA%\Claude-Data\…\claude-code-sessions\…\local_*.json` | The desktop app's session list: title, folder, when it was last used, which one you're looking at |
| `%USERPROFILE%\.claude\projects\…\*.jsonl` | Sessions run in a terminal, and the time of the last message. It does not read or show your conversations. |
| `%USERPROFILE%\.claude\sessions\<number>.json` | Which sessions are open right now |
| `%LOCALAPPDATA%\Claude-Data\…\claude-code-sessions\…\scheduled-tasks.json` | Scheduled tasks: name, schedule and last run |
| `REMINDERS.md` in your project folders | Reminders |

It deliberately never opens Claude's sign-in or account files.

---

## FolderHelper Pro

Everything in this guide is free. [FolderHelper Pro](https://suiteskills.gumroad.com/l/folderhelper-pro) is a paid upgrade ($29) that adds Today's summary, time tracking per project, pins and your own groups, a global hotkey, and skins. See the [README](../README.md#folderhelper-pro) for the full list.

**Upgrading:** after buying, you get a licence key and a Pro installer by email. Run the installer: it updates FolderHelper in place and keeps your settings, moves and reminders. Then open ⚙ Settings → **FolderHelper Pro**, paste the key and click **Activate**. One key works on up to 3 computers.

---

## Troubleshooting

**Clicking a session doesn't open it in Claude.**
Make sure the Claude desktop app is installed and has been opened at least once. Windows needs that to know what to do with `claude://` links. If Claude opens but shows the wrong page, a Claude update has probably changed its links (see the next section). Meanwhile, the 📁 button still opens the project folder.

**A terminal-only session doesn't open, or ＋ doesn't start a new session.**
These use links that haven't been fully tested yet. Use 📁 and start Claude from that folder instead, and please report it.

**The list is empty, or a session is missing.**
Click ⟳. Check the message at the bottom of the window: it says if Claude's folder couldn't be found or a file couldn't be read. If Claude has been updated recently, it may have moved its files.

**The orange ring is on the wrong session.**
It follows the session Claude says you looked at last. If you've left the Code tab (for example to Chat), it stays on the last Code session you were in. It catches up within about 2 seconds of switching sessions in Claude.

**Claude jumped to a different spot when I docked.**
Windows rearranges snapped windows when the screen space changes. Leave *"When docking, make Claude fill the rest of the screen"* switched on, and Claude will be maximized beside FolderHelper.

**The docked strip disappeared, or a window covers FolderHelper.**
Show it from the tray icon. It snaps back into its strip on its own within half a minute, and **Dock to left edge** in the tray menu fixes it right away.

**I can't find FolderHelper on the taskbar.**
That's on purpose: it lives in the system tray instead. Click the tray icon (bottom right; click **^** if it's hidden).

**"Windows protected your PC" when installing.**
The app isn't code-signed yet. Click **More info** → **Run anyway**.

---

## When Claude updates break something

FolderHelper relies on details of Claude that Anthropic hasn't documented and may change at any time:

- **Where Claude keeps its session files**, and what's in them
- **The `claude://` links** used to open a session or start a new one
- **Claude's window** (used to maximize it beside the docked FolderHelper)

So after a Claude or Claude Code update you might see: sessions missing or wrongly grouped, clicks not opening the right session, the orange ring stuck, or Claude no longer being maximized beside FolderHelper.

**What to do:**

1. Update FolderHelper if a newer version is available.
2. If it's still broken, report it (an Issue on this repository), saying which Claude version you have (in Claude: **Help → About**) and what stopped working.
3. In the meantime the 📁 button and Claude's own sidebar (**Ctrl+B**) still work.

**We will keep releasing updates** to follow changes in Claude.

---

## Uninstalling

Windows **Settings** → **Apps** → **Installed apps** → **FolderHelper** → **Uninstall**.

If you added it to the Startup folder, delete that shortcut too (`Windows key + R` → `shell:startup`). To remove its saved settings and moves as well, delete the folder `%APPDATA%\com.folderhelper.desktop`.

Uninstalling FolderHelper doesn't affect Claude or any of your sessions.
