# FolderHelper

**Claude Code folders, decluttered.**

Sorts your Claude Code sessions into Active, Recent and Archive, automatically, with reminders. A small Windows app that docks beside Claude where its sidebar used to be.

*FolderHelper is an independent project. It is not made by, affiliated with, or endorsed by Anthropic. Claude and Claude Code are trademarks of Anthropic.*

**📖 New here? Read the [User Guide](docs/USER-GUIDE.md).** It covers installing, the docked-beside-Claude setup, every button, and troubleshooting.

> **Heads-up:** this app reads Claude's own files and uses its `claude://` links, neither of which is an official, documented interface. **Updates to Claude or Claude Code may break parts of it.** We're actively maintaining it and will release updates when that happens. See [When Claude updates break something](docs/USER-GUIDE.md#when-claude-updates-break-something).

| Group | Rule | Look |
| --- | --- | --- |
| Active | Used today, or open in Claude right now | Green, at the top |
| Recent | Used in the last 3 days (you can change this) | Normal list |
| Archive | Idle longer than that | Folded away; click to open |

- **Green dot** = the session is open now. **Pulsing dot** = Claude is working on it.
- **Orange ring + "you're here"** = the session on screen in Claude right now. It follows you within a couple of seconds when you switch sessions in Claude itself. (It reads the "last looked at" time Claude saves for each session.)
- **Click a session** to jump to it in Claude. Hover a row for two buttons: 📁 opens the folder in File Explorer, ＋ starts a new Claude session in that folder.
- **Scheduled tasks** start a new session each run; only the newest run is listed, with a count of earlier runs.
- The list refreshes on its own every 5 minutes (you can change this), and whenever you bring the window back up.
- **Recent and Archive fold away**: click their headings. The app remembers which are open.
- **Move a session yourself**: hover a row and click ⋯ (or right-click the row), then **Move to Recent** or **Move to Archive**. A move only pushes a session down, and it lasts until you use that session again; then it goes back to Active on its own. **Back to automatic** undoes a move. Moves are saved in this app's own folder (`moves.json`), never in Claude's files.
- **Remove from list**: hides one-off sessions, or every run of a scheduled task (including future runs), in FolderHelper only. Nothing is deleted. Removed rows wait in a folded **Removed** section, where **Show again** brings them back.
- **It lives in the system tray, not the taskbar.** There's no taskbar button; use the tray icon instead (see [The tray icon](#the-tray-icon)). Closing the window only hides it to the tray.

## Scheduled tasks

The **Scheduled tasks** section lists the tasks set up in the Claude desktop app on this computer, soonest first, with when each runs next and how often. Click one to open its last run. Finished one-time tasks are left out, and paused ones go last. Claude may start a task a few minutes after the time shown. Tasks that run in the cloud aren't listed.

## Docking beside Claude

1. In Claude, press **Ctrl+B** to hide its own sidebar.
2. In FolderHelper, click **⇤**. It moves to the left edge of the screen, full height, and Windows reserves that strip the way it does for the taskbar.
3. Claude is maximized automatically to fill the rest of the screen, so it can't cover FolderHelper, even while you type in it. (Only Claude windows on the same screen; a minimized Claude is left alone. You can turn this off in ⚙ Settings.)

- To change the docked width, drag FolderHelper's right edge.
- **Undock** and **Hide to tray** are in ⚙ Settings → Docking, and in the tray icon's right-click menu. They're kept out of the window's top-right corner on purpose, because that corner sits right next to Claude's own buttons.
- Hiding to the tray gives the strip back until you show FolderHelper again.
- If it was docked when you quit, it docks again next time it starts. If Windows moves it out of its strip (after sleep, a restart, or plugging in a screen), it snaps straight back at your width.

## The tray icon

FolderHelper doesn't take up a taskbar button. It keeps an icon in the system tray instead, at the bottom right of the screen (click **^** if it's hidden there).

- **Click the icon** to show or hide FolderHelper.
- **Right-click the icon** for a menu: **Show FolderHelper**, **Dock to left edge**, **Undock** and **Quit**. (Pro adds **Morning summary**.)
- **Closing the window (X) only hides it to the tray.** Use **Quit** in the tray menu to really exit.

## Reminders

Put a file called `REMINDERS.md` in any project folder, one dated line per item:

```
2026-12-10 Send Etsy batch
- 2026-12-12 Renew domain
- [x] 2026-12-01 Done items are hidden
```

Due and overdue reminders appear at the top of the window, and a red badge shows beside that folder's most recent session. A grey badge means there are reminders, just not due yet. "Due soon" is 3 days ahead by default.

## What it reads, and what it never does

It only **reads** Claude's own files. It never changes, moves or deletes them, and never moves or renames your project folders. "Archive" is just a label inside this app.

| File | Used for |
| --- | --- |
| `%LOCALAPPDATA%\Claude-Data\…\claude-code-sessions\…\local_*.json` | The desktop app's session list: title, folder, last activity |
| `%USERPROFILE%\.claude\projects\…\*.jsonl` | Terminal sessions, and the time of the last message. The conversation is not shown. |
| `%USERPROFILE%\.claude\sessions\<number>.json` | Which sessions are open right now |
| `%LOCALAPPDATA%\Claude-Data\…\claude-code-sessions\…\scheduled-tasks.json` | Scheduled tasks: name, schedule, last run |
| `REMINDERS.md` in each project folder | Reminders |

Its own settings are saved in `%APPDATA%\com.folderhelper.desktop\settings.json`.

## FolderHelper Pro

FolderHelper is free. **[FolderHelper Pro](https://suiteskills.gumroad.com/l/folderhelper-pro)** ($29, one key for up to 3 computers) adds:

- **Today's summary:** each morning, at a time you choose, one box shows the reminders that are due, the sessions you worked in on your last working day, and the scheduled tasks that ran overnight.
- **Time tracking:** how long you worked in each project folder today, this week, last week or this month, worked out from the times of your Claude Code messages. Copy it as text for a timesheet or an invoice.
- **Pins and your own groups:** pin the sessions you use most to the top, and sort the rest into groups like "Clients" or "Etsy".
- **Global hotkey:** bring FolderHelper up from anywhere, ready to search.
- **Skins:** Match Claude, Match Windows, 7 ready-made skins, and a skin editor with shareable skin codes.

Pro uses the internet only to check your licence key with Gumroad. Like the free version, it only reads Claude's files and never changes them.

## Install

Download the installer from the [latest release](../../releases/latest) and run it. (Or build it yourself, below; the installer ends up in `src-tauri\target\release\bundle\nsis\`.) Windows may warn that the app is from an unknown publisher, because it isn't code-signed yet.

## Build it yourself

Needs [Rust](https://rustup.rs) and [Node.js](https://nodejs.org).

```powershell
npm install
npm run dev      # run it while working on it
npm run build    # make the installer
```

Run the logic against your own data without opening a window:

```powershell
cd src-tauri
cargo test                                   # the automatic tests
cargo test real_data -- --ignored --nocapture  # prints what the app would show
```

## How the code is laid out

```
src/                 the window (plain HTML, CSS, JavaScript)
src-tauri/src/
  lib.rs             app wiring: tray icon, commands the window calls
  platform/          everything that differs between Windows, Mac and Linux
                     (dock_windows.rs: docking to the screen edge)
  overrides.rs       sessions you moved to Recent / Archive by hand
  sources/           reads Claude's files (desktop list, history files, open sessions)
  sorter.rs          Active / Recent / Archive, folds scheduled runs, attaches reminders
  reminders.rs       reads REMINDERS.md (skips "STOPPED:" lines, which scheduled tasks log)
  settings.rs        your settings
```

Adding Mac or Linux should mostly mean filling in `platform/`. Docking is Windows-only for now. The Mac and Linux locations of the desktop app's data are guesses until they're checked on those systems.

## How "open in Claude" works

It uses the `claude://` links the desktop app registers with Windows:

- `claude://claude.ai/epitaxy/<desktop session id>` jumps to a session in the desktop app (tested; "epitaxy" is the Code tab's internal name)
- `claude://resume?session=<id>` reopens a terminal-only session (not yet tested)
- `claude://code/new?folder=<path>` starts a new session in a folder (the ＋ button; not yet tested)

These aren't documented by Anthropic and could change with an app update. If a link stops working, use the 📁 button.

## License

FolderHelper is **free to use**, including at work, and its code is public so you can see exactly what it does. It is **source-available, not open source**: it's released under the [PolyForm Shield License 1.0.0](LICENSE.md), which means you may not sell it, or use its code to make a product that competes with it. See [LICENSE.md](LICENSE.md) for the full terms.

FolderHelper is an independent project. It is not made by, affiliated with, or endorsed by Anthropic. Claude and Claude Code are trademarks of Anthropic.
