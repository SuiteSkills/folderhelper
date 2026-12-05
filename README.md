# Claude Folder Organizer

A small Windows tray app that sorts your Claude Code sessions by when you last used them, and shows reminders beside each project.

| Group | Rule | Look |
| --- | --- | --- |
| Active | Used today, or open in Claude right now | Green, at the top |
| Recent | Used in the last 3 days (you can change this) | Normal list |
| Archive | Idle longer than that | Folded away; click to open |

- **Green dot** = the session is open now. **Pulsing dot** = Claude is working on it.
- **Click a session** to jump to it in Claude. Hover a row for two buttons: 📁 opens the folder in File Explorer, ＋ starts a new Claude session in that folder.
- **Scheduled tasks** start a new session each run; only the newest run is listed, with a count of earlier runs.
- The list refreshes on its own every 5 minutes (you can change this), and whenever you bring the window back up.
- **Closing the window hides it to the tray.** Click the tray icon to show it again; right-click it → Quit to exit.
- To make Claude itself show only the chat, press **Ctrl+B** in Claude to hide its sidebar.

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
| `REMINDERS.md` in each project folder | Reminders |

Its own settings are saved in `%APPDATA%\com.claudefolderorganizer.organizer\settings.json`.

## Install

Run `src-tauri\target\release\bundle\nsis\Claude Folder Organizer_0.1.0_x64-setup.exe` after building (see below). Windows may warn that the app is from an unknown publisher, because it isn't code-signed yet.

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
  platform.rs        everything that differs between Windows, Mac and Linux
  sources/           reads Claude's files (desktop list, history files, open sessions)
  sorter.rs          Active / Recent / Archive, folds scheduled runs, attaches reminders
  reminders.rs       reads REMINDERS.md
  settings.rs        your settings
```

Adding Mac or Linux should mostly mean filling in `platform.rs`. The Mac and Linux locations of the desktop app's data are guesses until they're checked on those systems.

## How "open in Claude" works

It uses the `claude://` links the desktop app registers with Windows:

- `claude://code/<desktop session id>` jumps to a session in the desktop app
- `claude://resume?session=<id>` reopens a terminal session
- `claude://code/new?folder=<path>` starts a new session in a folder

These aren't documented by Anthropic and could change with an app update. If a link stops working, use the 📁 button.
