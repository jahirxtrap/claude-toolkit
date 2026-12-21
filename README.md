# claude-toolkit

A general-use toolkit of **Claude Code plugins** by jahirtrap. A plugin can bring a mod (a pane next to the chat, a line above the prompt), an MCP server, skills, commands or agents, or several of them together; each one installs on its own. This repository is also their marketplace: add it once, then install only the plugins you want.

```
[Claude Code] ──marketplace──> [a claude-toolkit plugin: mod, MCP server, skill, command]
```

Every plugin draws on each surface Claude Code has (the terminal, the desktop app, VS Code, the phone app) as far as that surface allows, and says so where it can't.

## Plugins

| Plugin | Includes | What it does | Command |
|---|---|---|---|
| **chess** | mod | Play chess against Claude in a pane, any time, without taking a chat turn. | `/chess` |
| **gworkspace** | mcp | Gmail, Drive, Calendar, Sheets, Docs, Tasks and Contacts for Claude, on your machine with your own Google client. | (none) |
| **meowzik** | mod | A music player beside the chat: YouTube, SoundCloud, Spotify and Suno, played by you or by Claude. | `/meowzik` |

## chess

**chess** puts a game against Claude next to the chat. You play White, Claude plays Black, and the game never takes a turn of the conversation, so you can play while Claude works on something else or waits for you.

- **Click to play:** click a piece => its squares light up (a dot on the empty ones) => click one. The arrows and Enter work too.
- **Claude thinks:** it gets the board drawn as text, both piece lists and the legal moves, looks at your threats and at its king's escape squares, then answers with its move and a short remark (a few seconds, Sonnet at low effort).
- **Grows with the pane:** resize the pane and the board follows, squares kept square and pieces scaled up.
- **English and Spanish:** pick the language in the pane and Claude talks to you in it too.
- **Your game is kept:** close the pane or Claude Code and carry on later; New game, Undo, and Ask Claude to move when a reply goes wrong.
- **Every surface:** a clickable board in the terminal and the desktop app, a move field in VS Code (e4, Nf3, O-O or e2e4), the board alone in the phone app.

The rules are complete (castling, en passant, promotion, check, mate, stalemate, the fifty-move rule and bare kings) and checked with perft against the reference counts.

See [`plugins/chess`](plugins/chess) for the code and its tests.

## gworkspace

**gworkspace** brings your Google account to Claude through [Workspace MCP](https://github.com/taylorwilsdon/google_workspace_mcp) (MIT, by Taylor Wilsdon), pinned at 2.4.2. The server runs on your machine and talks to Google through an OAuth client of your own, so your mail and files never pass through anyone else's app.

- **Gmail:** search and read mail and threads, download attachments, send, reply and draft, labels and filters.
- **Drive:** search, list, upload, create folders, copy, download, share and get links.
- **Calendar:** read and create events, free and busy time, focus time and out of office.
- **Sheets:** create spreadsheets, read and write ranges, format, tables, append rows, tabs.
- **Docs:** create and edit documents, read them as Markdown, comments, export to PDF.
- **Tasks and Contacts:** task lists and tasks; search, create and edit contacts and their groups.
- **Files stay where you say:** it attaches to a mail or uploads to Drive only from the folders you list in its settings.
- **Ready at once:** a small Rust launcher answers Claude's handshake and the list of tools from a snapshot of the pinned server in about 20 ms, and starts the Python server on the first call (about 5 s, once per session); a session that never touches Google never starts it. On its first start it downloads the launcher for your system from this repository's release `gworkspace-<version>`, checked against the release's `SHA256SUMS`.

**Your own Google client (once, free):**

1. Create a project in the [Google Cloud console](https://console.cloud.google.com/projectcreate).
2. Enable the APIs of the services you use under **APIs & Services => Library**: Gmail, Google Drive, Google Calendar, Google Sheets, Google Docs, Google Tasks and People (for Contacts).
3. In **Google Auth Platform**, fill **Branding** (the app name and a support email), set **Audience** to External and **Publish app** (while it is in testing, the session expires every 7 days).
4. Under **Clients**, create a client of type **Desktop app** and download its JSON.

**Install and sign in:** installing the plugin asks for that JSON, a folder for the session, your Google account and, optionally, the folders it may take files from (separated by `:`, or `;` on Windows). Then ask Claude something about your account ("read my latest mail"): it answers with a Google link => choose your account => Google warns that the app is not verified (it is yours, asking for full Gmail and Drive access) => **Advanced => Go to** your app => accept. The browser lands on `localhost:8761`, and the session stays in its folder; with the app published it does not expire.

Google exempts personal use from verifying the app: you, or a few people you know, accept that warning. Keep the client to yourself: an unverified app with these permissions is capped at 100 users, and its quota and standing are yours.

See [`plugins/gworkspace`](plugins/gworkspace) for its configuration.

## meowzik

**meowzik** is the Meowzik Discord bot as a Claude Code mod: the same player, the same buttons, in a pane next to the chat, and without Discord's limits (no cap on the queue, the history, the favorites or a playlist).

- **Any source:** a song name (searched on YouTube, or SoundCloud if you pick it), a YouTube or SoundCloud link, a whole YouTube playlist or SoundCloud set, a Spotify track, album or playlist (each song is looked up when it plays), or a Suno song.
- **Player controls:** the bot's buttons as a player's, with icons (⏮ ▶ ⏭ ⏹, then shuffle, loop for the queue or the track, autoplay and favorite, lit while on), a thick progress bar you drag to seek and a volume slider you drag or move with the arrows.
- **Mini player:** a one-row player above the prompt (back, play or pause, skip, stop, the song and its progress bar); the song opens the pane. Show it while music plays, always or never, and keep or hide the song in the status line, in `/config`.
- **Lyrics:** a Lyrics tab with the song's lyrics from [LRCLIB](https://lrclib.net), synced lines lit as they are sung; press a line to jump to it. When LRCLIB has none, a YouTube song uses the video's own subtitles, then its automatic captions.
- **Autoplay:** when the queue runs out it follows YouTube's mix or SoundCloud's recommendations for what you were listening to, skipping what already played in the session.
- **Lists without limits:** Queue, History and Favorites in tabs, page by page; press a song to play it now, queue it, move it, remove it or favorite it. They are kept in `~/.claude/meowzik/lists`, so they survive the session.
- **One player per session:** each Claude Code session plays on its own, with its own controls, cover and queue, and Back goes through what that session played. History and Favorites are shared, and no session overwrites what another saved. A session that closes leaves its queue for the next one.
- **One command:** `/meowzik` opens the player, and the bot's commands go after it, working even while Claude is busy: `play` (a song, link or playlist; alone, it starts or resumes; either way it opens the player), `pause`, `next` or `skip`, `back`, `stop`, `shuffle` and `autoplay` (on or off; alone, they switch), `repeat` (off, track or queue; alone, the next one), `volume` (0 to 100) and `favorite`, as in `/meowzik play daft punk` or `/meowzik volume 40`.
- **Claude plays too:** ask for music and Claude uses the mod's tools (`play`, `control`, `status`, `list`), so "play some Daft Punk", "skip this" or "what is playing?" just work.
- **Installs what is missing:** the first song brings mpv, the standalone yt-dlp (it carries the scripts that solve YouTube's challenges) and, when there is no deno, Node.js or Bun to run them, deno; all into `~/.claude/meowzik/bin` (on macOS mpv and deno come from Homebrew when it is there; on Linux it shows the command for mpv). Nothing else on your system changes.
- **YouTube's bot check:** when YouTube asks to confirm you are not a bot, point the mod at a cookies file (or a browser) in `/config`; like the bot it works on a copy and keeps the session YouTube rotates. Or switch the search source to SoundCloud, which needs no login.
- **Every surface:** the cover, the draggable progress and volume sliders and the field to add songs in the terminal and the desktop app; the field with seek and volume buttons in VS Code; the player, the lists and Claude's tools in the phone app.

Settings (in `/config`, under meowzik): the mini player, the song in the status line, the search source, the YouTube cookies file or browser, extra yt-dlp arguments, and the mpv and yt-dlp paths if you want your own.

See [`plugins/meowzik`](plugins/meowzik) for the code and its tests.

## Structure

```
claude-toolkit/
├── .claude-plugin/
│   └── marketplace.json   # the catalog: one entry per plugin
├── plugins/
│   ├── chess/             # chess against Claude in a pane (mod)
│   ├── gworkspace/        # Google Workspace for Claude (MCP server behind a Rust launcher)
│   └── meowzik/           # a music player beside the chat (mod)
├── scripts/
│   └── check.sh           # validate the marketplace, then validate and test every plugin
├── Cargo.toml             # Cargo workspace of the plugins with a Rust binary
└── .github/workflows/     # ci.yml runs scripts/check.sh; rust.yml builds the Rust binaries and publishes their releases
```

Each plugin keeps Claude Code's own layout inside its folder (`hooks/` for a mod, `.mcp.json` for an MCP server, `skills/`, `commands/`, `agents/`), so a plugin that mixes kinds stays in one place.

## Install

One plugin, in one step (Claude Code 2.1.275 or later):

```
/plugin install chess --marketplace jahirxtrap/claude-toolkit
```

Or add the marketplace once and install the plugins you want:

```sh
claude plugin marketplace add jahirxtrap/claude-toolkit
claude plugin install chess@claude-toolkit
```

From inside Claude Code it is `/plugin marketplace add jahirxtrap/claude-toolkit` and `/plugin install chess@claude-toolkit`, then `/reload-plugins`. To get new versions later, `claude plugin marketplace update claude-toolkit`.

To try a plugin without installing it:

```sh
git clone https://github.com/jahirxtrap/claude-toolkit && cd claude-toolkit
claude --plugin-dir plugins/chess
```

Built and tested on Claude Code 2.1.306.

## Develop

```sh
bash scripts/check.sh   # the marketplace validates, the catalog matches plugins/, every plugin validates and passes its tests
```

Adding a plugin is one folder under `plugins/` plus its entry in `marketplace.json`; [CLAUDE.md](CLAUDE.md) has the steps and the rules.

## License

MIT (see [LICENSE](LICENSE)).