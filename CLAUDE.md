# CLAUDE.md: claude-toolkit

A general-use toolkit of Claude Code plugins by jahirtrap, published as one GitHub marketplace (`jahirxtrap/claude-toolkit`; jahirxtrap is only the GitHub user, jahirtrap is the author). Each plugin is self-contained under `plugins/<name>/`; `.claude-plugin/marketplace.json` is the catalog that lists them.

## Layout

```
claude-toolkit/
├── .claude-plugin/marketplace.json   # the catalog: one entry per plugin
├── plugins/<name>/
│   ├── .claude-plugin/plugin.json    # name, version, description, author
│   ├── hooks/                        # a mod: hooks.json, register.tsx, tests
│   ├── types/index.d.ts              # a mod's $.state contract
│   ├── .mcp.json                     # an MCP server
│   └── skills/ commands/ agents/     # the other kinds, as Claude Code lays them out
├── scripts/check.sh                  # what CI runs: validate and test everything
├── Cargo.toml                        # Cargo workspace of the plugins with a Rust binary
└── .github/workflows/                # ci.yml runs check.sh; rust.yml builds and releases the Rust binaries
```

A plugin is organized by what it is, not by kind: one that brings a mod, an MCP server and a skill keeps them all in its own folder.

## Adding a plugin

1. Build it under `plugins/<name>/`. `plugin.json` carries `"author": { "name": "jahirtrap", "url": "https://github.com/jahirxtrap" }` and `"icon": "./assets/icon.svg"`, the plugin's icon. For a mod, the `plugin-authoring` skill writes the API types beside it; they and its `tsconfig.json` are generated and gitignored.
2. Add its entry to `.claude-plugin/marketplace.json`: `name`, `description`, `version` (the same as its `plugin.json`), `source: "./plugins/<name>"`, `category`, `tags` (the kinds it includes first: `mod`, `mcp`, `skill`, `command`, `agent`).
3. Run `bash scripts/check.sh` (the marketplace validates, the catalog matches `plugins/`, every plugin validates and the ones with tests pass them), then the devkit `find_*` checks over the plugin.
4. Add it to the README: a row in the Plugins table (with its Includes column) and a section of its own.

A change to a plugin bumps its version in both `plugin.json` and its marketplace entry. Users pick it up with `claude plugin marketplace update claude-toolkit`.

## MCP servers

A plugin's `.mcp.json` starts its server from the plugin itself: the server's code ships inside the plugin folder and runs from `${CLAUDE_PLUGIN_ROOT}`, the copy Claude Code installed, so it stays on the installed version until the plugin is updated. Never fetch the code when it starts (`uvx --from git+…`, an unpinned `npx -y <package>`). Third-party packages are pinned and nothing is built: a Python server runs with `uv run --no-project --python <requires-python> --with-requirements ${CLAUDE_PLUGIN_ROOT}/constraints.txt python -m <package>` and `PYTHONPATH=${CLAUDE_PLUGIN_ROOT}/src` in its `env`, so a new version reuses the environment of the same pins and starts in about 2 s (building per version with `uvx --from` went past the CLI's 30 s connect limit).

A plugin may put a Rust binary in front of its server (`plugins/<name>/Cargo.toml`, a member of the root `Cargo.toml`): `.mcp.json` runs `launch.py`, which fetches `<name>-<version>-<target>` from the GitHub release `<name>-<version>` (checked against `SHA256SUMS`) into the plugin's `bin/`. gworkspace's binary answers the handshake and the lists from `snapshot.json` and starts the Python server, the command after `--`, on the first call; run `snapshot.py` after every change to `constraints.txt` or to that command. `.github/workflows/rust.yml` builds six targets and publishes the release on a tag `<name>-<version>`; push the version commit, then the tag, and let the release finish before users update.

## Developing

- `claude --plugin-dir plugins/<name>` runs a session with the plugin loaded from the repo.
- `~/.claude/skills/<name>` linked to `plugins/<name>` (a junction on Windows) loads it in every session; `/reload-plugins` takes an edit.
- Type-check a mod with `npx -p typescript tsc -p plugins/<name>` once Claude Code has laid its types (any session that loaded it).

## Hard rules

1. **devkit conventions** apply: read the topic before writing code, run `find_format`, `find_duplication` and `find_hardcoded` over the plugin when done.
2. **No comments** in modules. English for code and identifiers.
3. **User-facing text is data:** a plugin that speaks more than one language keeps every string in a locale table (`locales.ts`), English by default.
4. **Colors live in one place** (`palette.ts`), measurements in one place (`layout.ts`).
5. **Branch on `e.surface`**, never on `'Input' in table`: the engine completes every surface's element table, so that check is always true. `mobile` has no `Input`, `Select` or `Client`; `terminal` has no `Svg`; `vscode` has no `Client`.
6. **A grid is `Box`es of fixed `width` and `height`**, never `Text` with a background: CConnect draws a background `Text` as a rounded chip sized to its content.
7. **JSON files end at `}`** with no trailing newline.

## Gotchas

- `claude plugin validate` reads a mod's `$.state` contract literally: keys inline under the plugin's name in `interface PluginState`; a contract exports types and nothing else.
- Each hook has a 10 s budget: `$.clock.sleep` counts, an in-flight `$` call does not.
- An MCP tool result too large for the model comes back to `$.tool.call` as `Error: result (...) exceeds maximum allowed tokens. Output has been saved to <file>.` without `isError`; read the saved file.
- The test kit has no `$.ui.focus` or `$.ui.scroll`; `ui.find` leaves `hover` out of `props` (read `ui.drawn()`).
- Marketplace names that look official are refused (`claude-plugins`, `claude-code-plugins`).

## Publishing

- The repo must be public for directories to list it.
- mods4claude.com: submit at `https://mods4claude.com/submit` with the repo URL and the mod name as in its `plugin.json`. They ask for `claude plugin validate` to pass.
- claudemod.com: submit at `https://www.claudemod.com/submit`.