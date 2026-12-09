# IVE — projects, worktrees and overviews: design notes

Final design of the `checkouts.html` mock, written as input for the implementation spec.
Serve with `cd internal-apps/ive && python3 -m http.server 8767`, open
<http://localhost:8767/mock/checkouts.html>.

Since 2026-10-18 the mock shows the app as the Rust code draws it (last synced 2026-10-22: run configurations,
temporary tabs, the tree and tab menus, Send to Terminal, the hub's contents search). Parts of this design the app does not have yet are marked *(not in the app yet)*; the
mock does not show them (they are in its git history). Run configurations: the README, "Run configurations".

## Model

- **Project**: a folder the user opened (a git repository, or a plain folder: "no git").
- **Checkout** (worktree): a working directory of a project. Its id is set once
  (`project@branch` at creation) and never changes, even when the branch in it changes.
  The first checkout is the main one (`dev`, `main`). New worktrees go in `<main checkout>/<worktrees>/<branch, / as
  ->`, where `worktrees` is read from the main checkout's `.ive.toml` (a relative path, no `..`; default `.worktree`).
  The atlassian repo's `.ive.toml` says `worktrees = ".claude/worktrees"`.
- A project with one checkout, or without git, hides the worktree level: its content sits
  directly under the project.
- **Base** of a checkout: the main branch for a worktree (`dev`); the remote for the main
  checkout (`origin/dev`). "Ahead/behind" and "since base" are computed against it.

What belongs where:

| Thing | Belongs to | Stored |
|---|---|---|
| Processes (terminal, Claude Code, runs) | worktree they run in | in memory |
| Run configurations | the folder holding `.run.toml`, in each checkout (each reads its own copy) | `<folder>/.run.toml` in the checkout, any folder but the root; values in `~/.config/ive/<profile>/vars.toml`, secrets in the OS wallet |
| Databases (data sources) *(not in the app yet)* | project | team: `<module>/.ive/databases/`; personal: `~/.config/ive/projects/<repo>/<module>/databases/`, passwords in the OS wallet |
| Scratches | project (never a worktree) | `~/.config/ive/<profile>/scratches/<project>/`, outside the repo; kept when a worktree is removed, never archived |
| Git log, stashes, branches | project (stashes are shared by all worktrees) | git |

No generated run configurations: only what is in the files.

## Window

- **No title bar.** The editor tab row is the top of the window; settings, minimize,
  maximize and close sit at its right end. Empty tab-row space is the drag area.
- **Left: tree** (sidebar on the `tree` colour, header: the project picker (see "Projects in the tree") + the
  folders menu + Select opened file + "Open project" menu with recent projects and "Open Folder…"). **Right: editor tabs.** Both header rows are 36 px. Tree rows are 24 px,
  Inter 13 px.
- Alt+F12 opens (or focuses) a terminal in the current tab's checkout. Escape closes menus.

## Tree

Only projects, worktrees, processes and files:

```
▾ A atlassian            ● 3 running
  ▸ dev
  ▾ GEN-817-ive
    ▾ Processes  2              [+ new terminal on hover; a click opens Run configurations]
        Claude Code
        ive
    ▸ internal-apps
      CLAUDE.md
▸ FI forge-installer  ⎇ main   (single checkout: branch pill on the project row)
▸ N notes  no git
```

- Click a **project** row → project overview tab; a **worktree** row expands and collapses (there is no worktree
  tab: its processes, changes and commits are its folders, see "Worktree folders").
- **Worktree row**: branch icon + name only (no colour dot, no change count, no ahead/behind, no hover action).
  A worktree's name is its folder's; the main checkout's is its branch.
- **Processes** folder is always present (even empty: no chevron then); its hover action, +, starts a terminal in
  that worktree; a click opens its Run configurations tab, its chevron folds it. There is no "New Claude Code" action
  anywhere.
- **Process rows**: icon by kind (terminal, Claude Code). Hover: Stop (Claude Code) or Close (terminal).
  A process that exits goes away.
- **Project row**: hover action Close project.
- **Folder rows** with a `.run.toml`: the folder icon with a run badge in its
  bottom-right corner (`folder-run.svg`, as IntelliJ's `nodes/module.svg` marks modules), no count; a click
  expands it (its runs are in Processes, see "Run configurations").
- **Virtual folders** (not on disk: `@hidden` for two or more hidden entries): icon + italic
  `@name` on a chip; `@hidden`'s is weaker (muted text, half-transparent chip).
- Middle click on a row: as a click, then the tab it showed is kept (see "Editor tabs").
- The tree's right edge drags to resize it (160 px at least, the editor keeps 320 px); double-click for 288 px.
- Not in the tree: databases, scratches, pins.
- Long child lists show 10 rows, then "Show 10 more · N of M".

## Editor tabs

- IntelliJ New UI style: the current tab is a rounded chip with a filled background and a thin
  blue outline (dark `#25324d` / `#35538f`, light `#e3ecfd` / `#a8c3f5`); others are flat with
  a rounded hover. The close × shows on the current tab and on hover only.
- Icon by kind (file type, overview, console kind, diff, commit, table, config). Scratches show
  their file-type icon with IntelliJ's scratch badge (clock) overlaid.
- No branch badge on tabs; the tooltip says `<branch or project> — <title>`.
- Where a tab belongs: project groups, worktree tints and module badges, below (in the app since 2026-10-24).
- Tab kinds: file, diff, commit, scratch, git log, process (terminal, Claude Code, run), project overview,
  run values, settings.
- A new tab opens right of the shown one.
- **Temporary tabs**: a click opens a project overview, or Settings, temporary (title in
  italic). It goes when another tab is shown, and a newly opened tab takes its place; one at a time. Double click on
  the tab, middle click on its tree row, or Keep Tab keeps it. Files, processes and the rest open permanent. Restored tabs
  are permanent; a temporary tab is not saved.
- **Tab menu**: a right press on a tab opens it at the pointer, without showing the tab. Items, no icons:
  - Keep Tab: a temporary tab only.
  - Stop, Kill: a process tab only (terminal, Claude Code, run). Stop sends SIGTERM to the program in the foreground
    (a run's: SIGKILL 5 s later if it is still there), Kill SIGKILL at once. Greyed when nothing runs in the
    foreground (an idle shell, an exited run).
  - a separator, when any of the above shows.
  - a file's tab (a file, a diff): Send to Terminal ▸, Find in Files…, Copy Path ▸, Open In ▸, Git ▸, as in the tree's
    menu (see Menus), then a separator.
  - Close, Close Other Tabs, Close Tabs to the Left, Close Tabs to the Right; the last three greyed with nothing to
    close. When the shown tab closes, the right-pressed one shows.
  - Escape or a press outside closes it. Styled as the Open project menu, as wide as its items.
- Middle click on a tab closes it.

## Processes

- A **terminal** is the only thing the user starts by hand. Typing `claude` in it turns it into
  a **Claude Code** process (tab and tree row rename, prompt becomes "Ask Claude…"); `/exit`
  turns it back into a terminal. The real app detects the foreground process.
- Running a **run configuration** adds a run to its worktree's Processes, after the terminals and Claude Code, and it
  stays there until removed: running, waiting, exited, stopped or failed, with its state (see "Run configurations");
  its output is its tab.
- Shell prompt shows `user:dir (branch)$`.

## Overviews

Opened as an editor tab by clicking a project. No header block: the editor tab names
it. A row of overview tabs, with the location on the right end of that row (muted, monospace,
full path on hover). Each overview remembers its selected tab.

### Project overview — tabs: Worktrees · Git · Scratches (Databases: not in the app yet)

Right end: project path (`~/Projects/atlassian`, or `… · no git`).

- **Worktrees** (see "Hidden worktrees"; in the app since 2026-10-20): one filter
  box over three groups drawn as the hub's sections and rows, with its keys row under them. The filter keeps the
  keyboard: ↑↓ select a row (on theme.selected), Enter opens it, Space hides or shows the selected worktree or adds the
  selected branch's worktree, Escape drops the selection, then clears the filter. Typing clears the selection, so
  Space types a space again. After Space the selection stays in place: the row now at the same position in its
  group (the next branch), else the first row after the group. A worktree added from a branch (here, the hub, or a
  click) shows collapsed in the tree; New terminal's expands, as it opens a terminal there.
  - **Worktrees**: the main checkout, then the shown worktrees by last use. Row: the worktree's colour as a left
    stripe, branch icon, label (the branch too when it differs), folder, grey tags ("N changes"/"clean", ↑/↓,
    "● n running" in green), last use. A click shows it expanded in the tree; Hide on hover (not on the main checkout).
  - **Hidden** (collapsible, only when there are some): the same rows faded, Show on hover.
  The filter stays at the top and the keys row at the bottom; the list between them scrolls, and ↑↓ keep the
  selected row in view (see "Scale rules").
  - **Branches without a worktree**: newest first, 10 + paging; "local" or "only on origin" (faded icon). A click
    adds its worktree where `.ive.toml` says, as New worktree did; "+ Worktree" on hover.
- **Databases** *(not in the app yet)*: IntelliJ-style data-source tree.
  - Row: `[LOCAL|QA|PRD] <module>` + engine and notes (`read-only · personal · 🔑 wallet`).
  - Rows tinted by environment, children included: prod red, qa blue, local none.
  - Source → schema (`main` for SQLite, `public` for PostgreSQL) → `tables (n)` → table;
    clicking a table opens it in a tab (grid view).
  - Filter box; 102 sources page 10 at a time.
  - Data: per app module local (team), qa (team, over SSH), prod (personal, read-only).
- **Git**: summary (recent commits · stashes · branches without a worktree) with "Open Git"
  (log tab: log, stashes, worktrees, branches without a worktree); clickable **Log** (commit
  opens a commit tab); **Stashes** ("shared by all worktrees"). No pull requests — not a git
  concept.
- **Scratches**: search over names and contents; groups Today · This week · This month · Older
  (Older collapsed), 10 rows per group + paging. Row: icon, name, first line, age.
  Opening a scratch shows `scratch of <project> · <path> · runs in ⎇ <worktree>`, with Run for shell
  scratches; it runs in the current worktree (see "Where project-level things run"). Hover a row: Rename, Delete.

Worktrees have no overview tab (removed 2026-10-20): their git and processes are in the tree, see "Worktree folders".
For the main checkout the base is the remote: "Since base" against `origin/dev` means unpushed work.

## Run configurations

In the tree, a folder with a `.run.toml` has the folder icon with a run badge and nothing else: no `@run`, no
`● n`. Its runs are rows in the worktree's Processes, after the terminals and Claude Code (updated 2026-10-20):

```
▾ Processes  5                               [+]
    ⌨ Terminal
    ⧉ Build misc  exit 1                    hover: ▷ Start · × Remove
    ⧉ MiscApplication  ● running            hover: ↻ Restart · ■ Stop
    ⧉ IVE  ● running · :8767
    ⧉ Misc - Ngrok  … waiting for Build misc
```

- **Run row** (Processes): icon (command, or HTML for a static server), name, its run's state
  (`● running`, `● running · :8767` for a server, `… waiting for <step>`, `exit <code>` (red when not 0),
  `■ stopped`, `✕ <why the chain failed>`). Every run of the worktree is listed, live or not, until removed. Actions on
  hover: Restart and Stop while it is live, Start and Remove once it exited. A click shows the run's tab; Run,
  Restart and Start show it too and unfold the worktree's Processes. Configurations that never ran are only in the
  Run configurations tab (▷ Run).
- A broken file: its `.run.toml` row has a warning icon, the error as its tooltip; the folder is a plain one (no
  badge).
- There is no folder overview tab (removed 2026-10-20).
- Run with variables that have no value opens a **values tab**, `Run <name>`: one field per missing variable the
  run (and its `before` steps) uses, masked for secrets, with where it goes ("stored in the OS wallet; vars.toml
  keeps a reference", or "saved to vars.toml"); Run (closes the tab and starts the run) and Cancel.
- From the tree, a run's output is its tab (read-only, no Stop inside); Run, Restart and Start there show it.
  `before` steps run as their own runs (own rows and tabs); the run waits ("Waiting for Build misc…") and starts
  when each exits 0.
- One run per configuration: starting it again (Run, Restart, Start, a `before` step) removes its exited run, row
  and tab, and adds the new run on top.
- **Run configurations tab** (proposal, 2026-10-20): a click on a worktree's Processes row (its chevron still folds
  it) opens `Run configurations` as a temporary tab: every configuration of every `.run.toml` in that worktree.
  - Bar: a filter (name, folder, command), **Flat | Tree**, the worktree and its folder on the right; under it a
    summary (`8 configurations in 3 files · 2 running · 1 broken file`).
  - Rows are the tree's rows (24 px, 13 px, same chevrons, hover and actions), in both layouts, at most 600 px wide.
  - Flat: one row per configuration by name, its folder muted after it. Tree: folders as the Files tree nests them
    (a chain of single folders is one row), each with `● n` live, folding; a folder's `.run.toml` opens from its
    hover action; its configurations in file order.
  - A configuration row: icon, name, the run's state, ▷ Run before it ever ran, Restart + Stop or
    Start + Remove on hover; the command in its tooltip (name, `run.<key>`, the command with built-ins and plain values
    filled in and secrets left as `${name}`, `serve <root> → :<port>` for a server, then the run's status and start). Runs started here keep the list shown; a click on a row
    with a run shows its output (the list, being temporary, goes).
  - A broken file is a `.run.toml` row with a warning, the error as its tooltip (last in Flat, in its folder in
    Tree); a click opens it.
- Mock data: `run/.run.toml` (repository-wide: Build all, Dep Check with a wallet secret), `internal-apps/misc`
  (build, migrate, MiscApplication with `before` and a missing secret, ngrok with a default), `internal-apps/ive`
  (IVE, and the mock itself as a static server with live reload), `lib` (a broken file). At scale: the `platform`
  project (`checkouts-data.js`, Faker, seeded) has 1000 configurations in 250 folders (`services/<domain>/<name>`,
  `apps/`, `tools/`, `infra/<env>`), each folder's stack (Maven, npm, Go, Cargo, Compose + Terraform) giving 2 to 7.
  The tab lists a checkout's own `.run.toml` files only.

## Where project-level things run

Scratches and tables resolve to: the current tab's checkout, else the project's last focused
worktree, else its first open checkout.

## Scale rules

- Built for a monorepo: 102 data sources (not in the app yet), 600 scratches (`checkouts-data.js`, Faker, seeded).
  Run configurations scale by folder: the tab lists a checkout's `.run.toml` files by folder.
- Every long list shows **10** entries with "Show 10 more", "Show all" and "or refine the search".
- A list that can grow to thousands (the Worktrees list's branches, Scratches, the Git log's views) fills its page and
  scrolls itself, drawing only the rows in view: "Show all" over 2,000 branches costs what 10 do. Its lines (group
  headers, rows, notes, paging) are one row high. The hub draws at most 80 rows per section ("80 of N · type to narrow").

## Worktree folders

Under a worktree (or a project with a single checkout), its content sits in folders: icon + name, as any folder,
no chip and no `@` (`@hidden` keeps its). In this order:

| Folder | Holds | Shown |
|---|---|---|
| Processes | terminals, Claude Code, then every run of the worktree with its state (`● running · :8767`, `exit 1`; Restart and Stop, or Start and Remove, on hover); a click opens the Run configurations tab; its + (on hover) starts a terminal | by default |
| Uncommitted | what `git status` reports | by the folders menu |
| Since base | every file the branch changed since it left its base: its commits' files and the uncommitted ones | by the folders menu |
| Commits | commits since the base, newest first: the first 10, then `Load 20 more · 10 of 32` adds 20 each click | by the folders menu |
| Files | every file, as above | always |

- **Badges only on request** (removed 2026-10-22, back 2026-11-03 behind `config.folder_switches.per_worktree`, off by
  default): by default the worktree row has none; the header's folders menu and Ctrl+Alt+1 to 5 switch folders, in
  every worktree at once. With `per_worktree`, a worktree row's hover shows a badge per folder (icon, count, a dot
  when set apart); a click switches it in that worktree, Alt+click in every worktree (while `every_worktree` is on). A switched-on git folder with nothing in it keeps its row, muted (icon faded), without a
  chevron, `· 0` after its name (`· no base` for Since base and Commits of a branch without a base) and why in its
  tooltip (`No commits since dev`). An empty Processes has no chevron; its + still starts a terminal. The folder still
  folds on its own, per worktree.
- **Changed files** (in Uncommitted, Since base and under a commit) show their mark after the name (M, A, D, R, U),
  a deleted one struck through; a click opens its diff (uncommitted, since base, or the commit's).
- **Commits**: the message without the prefix most of them share (`[GEN-817] IVE - Integrated Vibe Editor - `), then
  `sha · age`; a click (or its chevron) folds its files out and in.
- **Flat or grouped**: changed files are listed flat or grouped (the settings' `[git_files]` layout): Flat, a row per file by path, its
  folder after its name; Tree, folders as its Tree layout groups them (a chain of single folders is one row, each
  with its file count, none when it holds one file). Folders open shallowest first while the list shows at most 20
  rows; one you open or close stays so. **Alt+Shift+G** flips it from anywhere in the window.
- **Counts**: a folder's count follows its label as `· 4`, 11 px in the secondary colour at 75% (no pill), so it
  reads as a note, not a button.
- **Header**: the project picker (see "Projects in the tree"); its folder button sets the folders every
  worktree shows (see "Folders for every worktree").

Explored and dropped (2026-10-20): the header title switching whole views (Files / Changes / Commits / Processes,
Alt+1…5); then a header menu of layer ticks; `@name` chips, uppercase section headers and badge-opened headers for
the folders.

## Menus

A right press on a tree row, or on a tab, opens its menu at the pointer (`menus.js`; workspace/menu.rs). Both are
declared in Rune, `ive.rn`'s `config.tree_menus.main` and `config.tab_menus.main`, which `init.rn` edits, replaces,
or adds to: its own items run a Rune function, submenus nest, and `when` (kind, name and path globs, count, or an
async predicate that fills the open menu in) leaves items out. Items that do not apply are left out, then the
separators left dangling and the submenus left empty. A submenu opens beside its line (`▸`) on hover or click.

A row's menu applies to its file or folder (the selection in the app; the mock has no multi-select), a worktree or
project row to its root folder, a changed file to the file:

- **Send to Terminal ▸**: the terminals and Claude Code sessions, most recently used first (shown, or Enter pressed
  in them), each `title · worktree`, then New Terminal in the worktree. The path is pasted into the chosen one, which
  is shown; nothing is pressed. Relative to the terminal's folder (`../` included) when it works in the path's
  worktree, else absolute. A drag onto a terminal and the hub's Alt+Enter type paths the same way.
- **Open in Terminal**: a terminal in the folder (a file's folder).
- **Run**: a `.sh`, `.bash` or `.zsh` file runs as a shell scratch does; a folder with a `.run.toml` lists its
  configurations.
- **Find in Files…**: the hub searching the contents of the file or folder (see Hub, Contents).
- **Copy Path ▸**: Copy Absolute Path, Copy Relative Path (to the worktree), Copy File Name.
- **Open In ▸**: Reveal in Files (Finder), Open in Default App (files), Open in Browser (`.html`, `.htm`, `.svg`),
  Open in New Window (files). The mock does nothing for them.
- **Git ▸**: Show Diff (an uncommitted file), Compare with Base Branch (a file changed since the base), Show History
  (a Git log tab, `History · <name>`, of the commits that changed the path, following a renamed file; the mock lists
  the project's log), Add to .gitignore (tree only; anchored lines, `/path`, `/folder/`).
- **Compare Files**: two selected files in a diff tab (not in the mock: no multi-select).

## Folders for every worktree (in the app since 2026-10-22)

Each worktree's badges are its own, so showing Commits everywhere took a click on each worktree. Now there is a set
of folders **every worktree** shows (Processes and Files in a new profile; the mock starts with all five, changed files in Tree), which new worktrees get too:

- **Projects header**: a folder button left of Select opened file opens a menu, "In every worktree", with a tick per
  folder (Processes, Uncommitted, Since base, Commits, Files); a click switches that folder in every worktree. Under
  them, one row "Changed files" with a Flat | Tree switch (the run configurations tab's), the layout Alt+Shift+G
  flips (see "Worktree folders"). Each row shows its shortcut on its right, muted, as `init.rn` binds it:
  **Ctrl+Alt+1 to 5** (`act::ToggleFolderEverywhere`, window scope, as Alt+Shift+G), Alt+Shift+G after the
  switch. Not Alt+Shift+1…5: with Shift a digit key arrives as `!`, `@`, … depending on the keyboard layout.
- **Badges** on the worktree row (a click: this worktree only; Alt+click: every worktree; a dot when set apart) were
  removed on 2026-10-22: the menu is the one way. A worktree set apart earlier keeps its own set until Reset.
- Switching a folder for every worktree also ends the worktrees set apart on that
  folder, so every worktree then shows what the click showed. When some are set apart, the menu ends with
  "Reset N worktrees set apart" (the worktrees in its tooltip), which ends them all.
- In the app: the set is `shown_folders` in `state.toml`; a checkout keeps its own full set as before, and one nobody
  changed follows every worktree's.
- Explored and dropped (2026-10-22): Alt+click without the menu (hard to find, no reset); one set for all with no
  worktree set apart (`global`); the set in `init.rn` as `config.shown_folders`.

## Projects in the tree: all, one or a few (in the app since 2026-10-22)

With several projects open, the tree is long and the hub mixes them all. The header's title, which said
`Projects`, is a picker that works as the folders menu: **All projects ▾**, the one project shown with its badge
(`A atlassian ▾`), or `2 of 4 projects ▾`.

- A click opens a menu under the header, as wide as the tree: All projects (with how many are open, ticked while all
  show), then each open project with a tick while it shows, its badge and `● n running`.
- A project's row shows it or leaves it out; the menu stays open. The last project shown stays. All projects brings
  every one back. Projects left out stay open (their tabs, terminals and runs carry on); they are only out of view.
- **The hub follows it**: its "all" scope is the projects shown (the scope chip and the `:` list's first row read
  `All projects`, the one project, or `2 of 4 projects`); with one shown, Tab's stops and the `:` list skip its
  project row. Recent, Changed, Running, file search and New terminal leave the other projects out. A worktree scope
  still narrows within its project.
- Opening a project shows it; closing one forgets it; Select opened file on a tab of a project left out shows it.
  Alt+F12 with no tab opens a terminal in the tree's first project.
- Kept per profile as the projects left out (`hidden_projects` in `state.toml`), so a project opened later shows;
  the mock keeps them in the hash (`hidden=`).
- Explored and dropped (2026-10-22): one project at a time (picking it showed it alone).

## Hub (Ctrl+E)

IntelliJ's Ctrl+E (Recent Files), widened into one place for everything recent and for finding any file. Mocked
in `hub.js`, `hub.css` and `components/checkouts/hub.html`; it searches the monorepo's real 22k tracked paths
(`data/files.gz`, regenerated by `tools/hub-files.sh`), with made-up contents.

- **A temporary tab** (italic, `Hub`): Ctrl+E opens it in the temporary slot, opening an item replaces it. Kept
  (double click, Keep Tab), it stays as a dashboard.
- **Escape steps back**: from the worktree question to the list, then clears the search, then (search empty) leaves
  the hub for the tab shown before.
- **Keyboard first**: the query always has the keyboard. ↑↓ (or Ctrl+J/K, Ctrl+N/P, PgUp/PgDn) move, Enter opens,
  Alt+1…9 opens the numbered row, Shift+Enter opens behind and stays (opens several), Alt+Enter types the path into the
  last terminal (the most recently used worktree's copy), Ctrl+Y copies it, Tab cycles the scope, Ctrl+E again toggles "changed only" (IntelliJ's second Ctrl+E).
- **Scope** (chips right of the query): all projects, a project or a worktree. Tab cycles All → the back tab's project
  → its worktree (its own, else the most recently used) → a scope picked with `:`; `:` (or the `:…` button)
  lists the open projects with their worktrees nested, most recently used first, Enter or Tab picks one and clears
  the query; Backspace on an empty query goes back to All. In a worktree scope, files open there without asking, and
  Recent, Changed and Running show that worktree's rows plus the project's own (scratches, commits). Kept in the
  hash (`scope=`). `:42` instead goes to line 42 of the tab shown before the hub (as VS Code's Ctrl+P); `file:42` and
  `:42` scroll the editor to the line and mark it.
- **Worktrees**: a row in one worktree is marked with it (its colour and name) and opens there: Recent tabs, changes,
  processes, files of a single-checkout project. A row in several (a file or a run configuration of a project with
  worktrees) says `4 worktrees`, and Enter asks: the worktrees, most recently used first (age, or `never`), with
  their state for that row (`● open`, `running · :8080`), the preview showing the picked one's copy; typing filters,
  Enter (or the first row: Enter, Enter) opens there, Shift+Enter carried over opens behind.
- **Worktree recency** is the last time the worktree was used: any of its tabs shown (file, terminal, Claude Code,
  run output, overview, diff; read from the hub's history of shown tabs), input typed into one of its terminals or
  Claude Code sessions, or a run started in it (also when a tab elsewhere is shown, e.g. a session working
  in the background). In the app both go into state.toml (history bounded), so the order survives a restart.
- **Empty query**: three sections in one list.
  - *Recent*: every kind of tab (files, scratches, processes, overviews, diffs, commits, Git log,
    Settings), newest first, with its worktree chip and age; open tabs marked `● open`, closed ones greyed and
    reopened by Enter. Processes that ended drop out.
  - *Changed*: uncommitted files of every worktree of every open project, with their mark.
  - *Running*: live processes and runs.
- **Typing searches files** of all open projects (and scratches) with fzf's matching: v1 fuzzy scoring with
  path-scheme boundaries, smart case, extended syntax (`'exact`, `^prefix`, `suffix$`, `!not`, space = AND,
  `a | b`), matched characters highlighted, counter `matched/total · ms` (about 5 ms over 23k paths in the mock). One
  row per project path, not per worktree (see Worktrees). Up to five matching Recent rows come first; Files skips those. `file:line` opens at the line.
- **Excluded files** (below folders named in `init.rn`'s `config.excluded`, default `target`, `node_modules`,
  and gitignored ones) are not searched unless the `Excluded` switch (Alt+I) is on; while off, the key strip says how
  many were left out. Their rows carry an `excluded` or `ignored` tag in the tree's excluded colours. The mock has a
  sample of the repo's real ignored files (150 per ignored folder, listed in GEN-817-ive, so tagged with it).
- **Prefixes** switch what is listed: `>` actions (New terminal, New scratch, Git log, Close Other Tabs, theme…),
  `@` processes and run configurations (Enter asks the worktree, then shows its live run or starts one), `#` worktrees and branches (Enter
  on a branch without a worktree creates it).
- **Preview** on the right, as `fzf --preview`: the file's text (line highlighted for `file:line`, from a few lines
  above it), a change's diff, a process's last lines, a worktree's summary.
- **Contents** (Ctrl+Shift+F from anywhere, or in the hub; a menu's Find in Files… on its file or folder): the query
  searches the files' lines instead of their names. Plain text from 2 characters, smart case; Alt+R (`.*`) a regex,
  Alt+W (`W`) whole words; an invalid regex says why. One row per matching line, `path:line` and the line with its
  matches highlighted (a long line cut around its first match); Enter opens the file at the line, the preview shows
  the lines around it. It searches the scope's worktrees and, for All or a project, the scratches; or the files and
  folders picked in a menu, named in the section (`Contents of src +1`), which Backspace on an empty query drops.
  Gitignored and excluded files only with Alt+I, but a folder picked on purpose is searched even when ignored itself.
  Counter `n matches in m files`; the list stops at 2,000 lines. The mock searches the text its files and scratches
  have.

Further ideas, not mocked:

- Frecency instead of plain recency; pinned rows on top of Recent.
- Recent locations (IntelliJ's Ctrl+Shift+E): the places edited, with a line of context each.
- Jira keys: `GEN-817` finds the branch, its worktree, its commits and the ticket.
- Commits by subject (`~`), stashes; recently closed projects to reopen.
- Search runs off the UI thread over an index kept by the OpenPaths watcher; the list streams like fzf does.

## New terminal (Ctrl+Shift+T)

Starting work somewhere, often on a branch that has no worktree yet. Ctrl+Shift+T (window scope, so it works in a
terminal too; Ctrl+N stays the shell's next-history) opens the hub as a temporary **New terminal** tab that only asks
where the terminal goes: a section per project with its worktrees. The list keeps one shape before and while typing
(redesigned 2026-10-30): typing filters and ranks inside each section; sections never move, so the eye keeps its place.

By default only worktrees (*not in the app yet*; the app shows branches always):

```
⊙ gen                                                           [⑂ Branches 14]   2/6
▸ atlassian  ~/Projects/atlassian                                              1 / 3
    1  ⑂ GEN-817-ive                                  ● 2 running   now
▸ forge-installer  ~/Projects/forge-installer                                  1 / 1
    2  ⑂ main                main checkout                          3d
▸ platform  ~/Projects/platform                                                0 / 1
       No match
key strip: … 14 branches match · Ctrl+Shift+T shows them
```

- **Branches without a worktree are hidden by default.** The **Branches** switch in the query row (its count: all
  such branches, or those the query matches) or **Ctrl+Shift+T again** shows them, as Ctrl+E again switches the hub to
  changed only; the choice stays for the next Ctrl+Shift+T until IVE restarts. While hidden, a query that matches
  branches says so in the key strip: `14 branches match · Ctrl+Shift+T shows them`.
- **No worktree matches at all**: the branches show by themselves (the switch drawn on, dashed; the strip says `No
  worktree matches: showing branches`), so a branch name typed in full still lands on its branch. A query matching a
  worktree again hides them.

With branches shown (in the app since 2026-10-30), each project groups its Worktrees and its Branches:

```
▸ atlassian  ~/Projects/atlassian                                            9 / 38
  Worktrees                                                                  2 / 4
    1  ⑂ dev                 main checkout            ● 2 running
    2  ⑂ GEN-817-ive                                  ● 1 running   now
  Branches · new worktree                                                    7 / 34
    3  ⑂+ OHQ-330-bandwidth                                         2h
    4  ⑂+ GEN-747-monitor    [origin]  (faded icon)                 1d
       … 2 more; type more to narrow
▸ forge-installer  ~/Projects/forge-installer                                0 / 3
       No match
```

- Header: the project's name and folder; while typing, matched / all at the right. Each group's header says the same
  for the group (`2 / 4`), its total before typing.
- Worktrees: the main checkout first (`main checkout`, its main-branch icon), then the others most recently used
  first; a worktree's branch shows after its name when it differs. A project without git has only its own row.
- Branches · new worktree: before typing the 5 newest (newest commit first) and "… n more branches; type to filter"; while
  typing the 20 best of the project. The mock badges their icon with +; the app keeps the project's favicon there.
- A project with no match keeps its header and one "No match" line; a group with no match says "None match".
- Matching is the hub's fzf matcher (same syntax: `'exact ^start end$ !not a | b`) over "project.name detail", so
  `atlassian.` narrows to one project; the project part highlights nothing. The counter at the right of the query
  row says matched/all over every project.
- Ages are one short format in a fixed right column: `now`, `12m`, `3h`, `4d`, `3w`, `5mo`, `2y`. The project's name is
  said once by its header, not on every row.
- A branch only on a remote has the remote's name as a chip after it (`origin`) and a faded icon; a local one has
  neither. A remote branch whose name a local one has is left out (the worktree would check out the local one).
  Typing `origin` narrows to remote-only branches.
- Enter on a worktree: a terminal there. Enter on a branch: New worktree (a local branch tracking the remote first,
  when remote-only; no fetch, no fast-forward), then a terminal in it. Either way the tab shows the terminal and the
  tree shows its worktree expanded, the terminal under its Processes. A failure (folder exists, git error) stays in
  the hub as a note and opens nothing.
- The preview says what Enter does: the processes already running there, or the worktree's folder and that it comes
  from `.ive.toml` or the default.
- Keys: ↑↓ move, Enter (in the mock its label follows the row: new worktree + terminal on a branch), Ctrl+Shift+T
  show / hide branches, type to filter, Escape clears then goes back, Ctrl+E switches to the full hub. The query
  prefixes (`>`, `@`, `#`, `:`) do not apply here.
- The mock also takes Alt+Shift+T (browsers keep Ctrl+Shift+T); `#tab=newterminal` opens it, `&br=1` with branches.

## Hidden worktrees

A worktree with work parked for later clutters the tree. Hiding it changes nothing on disk (files, branch, processes
stay); it leaves the tree, the hub (search scopes, changes, file choices) and New terminal. Only the project page's
Worktrees section lists it, under Hidden, with Show. Its open tabs (files, terminals, Claude Code) stay open. The main
checkout cannot be hidden. Hide is on the worktree's tree row (on hover) and on its project page row. When all but the
main checkout are hidden the project drops its worktree level, as with a single checkout. Kept per profile (in the app:
saved state); the mock starts with GEN-811 hidden and does not keep changes on refresh.

## Branch of a worktree named otherwise

A worktree's tree row is named after its folder; most are named after their branch too, but not all:
`IDP-30-reserved-subdomain` is on `IDP-30-Reserved-subdomain-returns-404`, Claude Code's
`.claude/worktrees/navigation` on `worktree-navigation`. The row then says the branch too, so the tree is not
lying about what is checked out. The main checkout is left out: its row's name is its branch already. A detached
worktree says nothing extra (yet). The tooltip names folder, branch and path in every look.

In the app (2026-11-03): **After the name, grey**, `IDP-30-reserved-subdomain  IDP-30-Reserved-subdomain-returns-404`,
in the tag size and the secondary grey, as a project's `● n running`. The row is built by a script,
`config.worktree_row` (README), from the checkout's data: `ive.rn`'s builds this look, and `init.rn` can build any
other from texts, grey texts, pills, icons and tooltips (all the looks below but First row inside). It runs once per
checkout and again when the checkout's data changes, never while drawing. The looks are in the Mock menu, "Branch on
a worktree row", to compare:

- **Pill**: the branch on a chip with the branch icon, as a single-checkout project shows its branch. Loudest; reads
  as a second name, and two pills (project + worktree) stack up.
- **Branch first, folder grey**: the branch is the row's name, the folder follows with a folder icon. What the branch
  icon promises, but the row no longer matches the path, the tab owner names or Copy Path.
- **≠ mark**: only `≠` after the name, the branch in the tooltip. Quietest; says something differs, not what.
- **First row inside**: an open worktree starts with a grey branch row. Costs a row per worktree and nothing when folded.
- **Off**: folder name only, the branch in the tooltip.

Open: when the branch only adds a known prefix (`worktree-<folder>`, Claude Code's naming) or differs in case, it could
count as the same name and show nothing. A long branch widens the row; the tree scrolls sideways for it.

## Settings › Appearance and Scripts

Synced with the Rust code on 2026-10-23 (`docs/superpowers/specs/2026-10-23-user-themes-design.md`). Settings has
Appearance, Scripts, Updates and Third-Party Software; colours are set in themes and `init.rn`, the defaults are in
`theme.toml`.

- **Appearance**: Mode (Same as OS, Dark, Light) picks the look; Theme picks where it comes from: Default (IVE's own),
  then one button per `themes/<name>.toml` next to `init.rn`, sorted, wrapping. A theme holds both looks and only
  what it changes. A picked theme whose file is gone stays, muted, after the others; the default applies meanwhile.
- **Scripts**: the version line, then "Customising IVE" with Copy instructions at its right, and general instructions
  for a person or an agent, the profile's real paths filled in: where changes go and the two read-only references
  (`ive.rn`, `theme.toml`), keys/mouse/menus/excluded folders in `init.rn`, themes in `themes/<name>.toml`, adjusting
  any theme with `config.theme.<path>` in `init.rn`, and checking a load (`scripts.log`, MCP `script_status`). Copy
  takes the same text, plain, with the README's URL. Then the README link and the links to `ive.rn`, `theme.toml`
  and `settings.toml`. The page scrolls above "Saved to …".
- Dropped from the earlier proposal: the `Task:` line and starter chips, the Files table with Copy path, the Quick
  reference blocks, and `scripting.md`.

## Drag and drop, copy and paste (in the app since 2026-10-23, `dnd.js`)

Mock: `checkouts.html#tab=conflicts` opens the Conflicts tab for a copy with three conflicts. The app's spec is
`docs/superpowers/specs/2026-10-23-drag-and-drop-design.md`; where they differ the app has: the drop modifiers as
`config.drop_modifiers = #{ force_copy, force_move }` (macOS Option and Cmd), `.git` and nested worktrees left out of a
copied folder, at most 20 000 files and 4 GiB per copy, one copy at a time, and the drop row as a background only.

- **Picking rows.** Ctrl+click adds or removes a tree row, Shift+click picks the rows from the last one; a plain click
  picks the row and does what it always did. Files, folders and processes can be picked; Escape drops the picks.
- **Files and folders** drag onto a folder, a worktree or project row (its root) or a worktree's Files row, in any
  project; on a file, its folder. Dragging a picked row carries every picked file and folder (one inside another
  picked folder goes with it). A hint under the pointer says what the drop does: `Copy 2 items to dev · lib`.
  - Same worktree: move; another worktree or project: copy. Ctrl copies, Shift moves.
  - Refused (hint says why): into itself, or a move onto the folder it is already in.
  - **Layout.** Files from one folder go straight in. From different folders of one worktree, the drop asks with a
    menu at the pointer: *Keep folders, from `<their common folder>/`* or *Flat, all into `<target>/`*. From several
    worktrees or projects it is always flat (no common folder makes sense across them); the hint says so.
- **Copy and paste.** Ctrl+C (or Copy in the row menu) copies the picked files; Ctrl+V (or Paste) on a folder pastes
  them keeping their folders under their common one; from several worktrees, flat. Pasting a file onto its own place
  makes `name (2).ext` without asking.
- **Processes** drag onto a worktree or project (its row, its Processes row, or a single-checkout project's row), in
  any project. A drop **moves** terminals and Claude Code there: IVE files them under the target (tree row, tab
  underline, Send to Terminal's relative paths); the shell is not touched (no `cd`, no restart). The moved process
  stays there until its working directory changes again: into another worktree or project, it follows as today;
  anywhere else, it stays. A move outlives a restart of IVE. **Runs stay** with their worktree's `.run.toml` (the hint
  says so). Ctrl+drop starts the same things there instead and the originals keep running: a new terminal, a new
  Claude Code, the target's own copy of a run (refused for one whose `.run.toml` is not there).
- **Conflicts tab.** When anything written would land on something already there, nothing is written; a `Copy
  conflicts` (or `Move conflicts`) tab opens:
  - Title: `Copy 7 files from GEN-817-ive, IDP-30-… to dev · internal-apps/ive/mock`; under it how many are in the way,
    the layout, and "nothing is written until you press Copy".
  - **All** Replace | Skip | Keep both sets every conflict at once.
  - A table, one row per conflict: File (where it goes, under the target), From (the worktree's colour stripe,
    worktree · path), Incoming and There now (lines · bytes), Why, Action (Replace | Skip | Keep both).
    Why: `differs: +1 −0 lines`, `same content` (starts on Skip), `also coming from <worktree> · <path>` (two incoming
    files with one name, flat), `a folder of that name is there`. The last two offer no Replace. Keep both shows the
    name it gives (`as mock (2).css`). A click on a row shows both texts side by side.
  - `N files go in without a conflict`, folded. Copy (Move) stays greyed until every row has an action; the line
    beside it sums up: `copies 4, replaces 1, skips 1 · 1 to choose`. Cancel writes nothing.
- After a drop or paste the target unfolds, the written files are picked, and a line under the tree says what
  happened (`Copied 7 files to dev · internal-apps/ive/mock · skipped 1`). A move removes what it moved; skipped
  files stay, with their folders.
- Open: undo (Ctrl+Z after a drop); dropping onto the editor (a terminal already types the paths); dragging files out
  to the OS file manager and in from it; Cut (Ctrl+X); whether a move across worktrees should be allowed at all, or a
  Shift+drop should only ever copy.

## Selecting text, failed tabs and notices

Added 2026-10-23 in the app (`docs/superpowers/specs/2026-10-23-selectable-text-and-errors-design.md`); the mock does
not draw it yet.

- Read-only text worth pasting elsewhere selects like a web page (drag, double click a word, triple click the
  block); Copy is the editor's Ctrl+C. Buttons, rows, menus and tooltips do not select.
- A failed tab: the summary in the error colour with **Copy error** at its right, a grid of details (label muted,
  value monospace), then the program's last lines in a bordered monospace box.
- Notices: panels stacked at the bottom right of the main window, 420 px wide, error-coloured border on the sidebar
  colour: a muted time line with Copy and ×, then the text in the error colour. At most five.

## Attention: a process that wants the user (in the app since 2026-10-25)

Claude Code, Codex or a build in a terminal says when it finished or waits for an answer; IVE shows it until the user
looks. IVE reads only standard terminal sequences and knows no agent; each agent is set up to send them (README).

- **What raises it**, from the program's output: `OSC 9;<text>` (iTerm2; not `9;4`), `OSC 777;notify;<title>;<body>`
  (Ghostty, VTE), `OSC 99` (kitty): the text; `BEL`: "rang the bell"; `OSC 9;4` going from busy to `0`: "finished".
  Claude Code: `preferredNotifChannel` `iterm2` (or `ghostty`, `kitty`, `terminal_bell`); Codex: `[tui] notifications`.
- **Only while the user is not looking**: nothing is raised for the shown tab while IVE's window is in front.
  Showing the tab with the window in front clears it. A newer call replaces the text and keeps the first call's time.
  Only live output of hosted terminals counts: a replay holds calls the user saw.
- **Where it shows**, one colour (`--attention`, amber: not the green of running nor the red of failed):
  - the process's tab: a dot at the top right of its icon, the text in the tooltip;
  - its tree row: the same dot, then `● <text>` after the title;
  - a folded project, worktree or Processes row: `● n waiting`;
  - the tab row's right end, left of Settings: IntelliJ's Notifications bell (`notifications-20.svg`) with the dot,
    only while something waits. A click lists them, longest waiting first (icon, title · worktree, the text, age);
    a row shows that process;
  - the hub (Ctrl+E): **Waiting** first, above Recent; Running shows the text instead of the state.
- **IVE in the background**: a desktop notification through the OS (freedesktop notifications on Linux, the
  notification centre on macOS), title `<process title> — <worktree>`, body the text; one per process, a newer call
  replaces it. A click raises IVE and shows the process (Linux). When IVE comes to front it withdraws its desktop
  notifications: the bell lists what still waits.
- Not done: the window's urgency hint (gpui has no API for it); keeping a call made while IVE was closed (the pty
  host would have to hold it).
- Mock: the Mock menu (dock icon by Settings) sends a notification, a bell or a progress end to a process that is not shown,
  and sends IVE to the background (the window dims; the dark panels at the top right stand in for the OS's).

## Where a tab belongs (in the app since 2026-10-24)

The mock shows it as the app does (`ident.js`); the Mock menu's **Open demo tabs** (dock icon by Settings) opens a busy day's tabs across
projects, worktrees and modules.

- **Favicons.** A project's `.favicon.<ext>` at the root of its main checkout is its icon (`svg`, then `png`, `jpg`,
  `jpeg`, `ico` when there are several). Any folder with a `.favicon.*` of its own is a module of a monorepo; a path
  belongs to the deepest module above it. Read with the hub's index of each checkout.
- **Project groups.** With tabs of more than one project open, the tab row groups them by project, in the order each
  project's first tab shows; a group's head is a chevron, the project's favicon (or initials) and name. One project
  open: no groups. A project's own tabs (scratches, Git log, commits, its overview) are in its group; tabs of no
  project (Settings, the hub) in one group without a head.
- **Frame** (2026-10-25). A group with a head has a 1 px frame round its head and tabs (radius 8, 2 px round the
  tabs, 6 px between groups), folded or open; the group holding the shown tab has it in the shown tab's outline
  colour. Folded, the frame holds the head and its one tab, and that tab, shown, keeps its fill but not its own
  outline. Tried in the mock against a shared background, a darker track, an underline, a Chrome-like pill head and
  rules between groups. Tabs are 27 px and the frame 31 px: odd heights centre on whole pixels in the row's 35 px.
- **Worktree runs.** In a group a worktree's tabs sit together: the main checkout's first, then the worktrees in the
  order dragged in the group's menu, else as each first shows; the project's own tabs last.
- **Tint.** A tab of a worktree other than the main checkout has its worktree's colour as background (12 %, 18 %
  hovered; the shown one 22 % over its fill, outline 45 %), while the row spans more than one worktree. The main
  checkout never has a colour. Replaces the diff tabs' underline.
- **Fold.** The chevron folds a group to its head, its tab count and its current tab (the one shown last), which shows
  its worktree's name after its title (muted for the main checkout; none in a project without worktrees). Saved per
  project in `state.toml`.
- **Group menu.** A click on the head's name: the group's tabs under a head per worktree (branch icon, name, a rail in
  its colour), the project's own under **Whole project**, a tick on the current tab. A click shows a tab; a tab drags
  within its worktree, a worktree's head among the others (saved per project); Escape or a press outside closes it.
- **Badge.** A module's favicon, 10 px on the lower right of a tab's icon, ringed in the tab's background, while the
  row has more than one owner; under a head only a module's (the head names the project), without heads the project's
  too.
- **Tree.** A project row shows its favicon in place of its initials (the picker too), a module folder its favicon in
  place of the folder icon (its run badge goes), a worktree row a 2 px rail in its colour left of its chevron.
- **Hub.** As before, plus the badge on each row's icon: its module's favicon, else its project's.

## Closing a group's tabs (in the app since 2026-10-28)

Close is Ctrl+Shift+W (a terminal goes on in Processes), Stop is Ctrl+Shift+Q (a process tab's process ends for good;
another tab just closes). Neither asks first.

- **Head.** The count of a folded group turns into an X while hovered; an open group's head shows the X in that slot
  while the head is hovered. X closes every tab of the group, Shift+X stops them (the X shows the Stop icon while Shift
  is down). A middle click on the head does the same, Shift+middle click stops.
- **Menu rows.** Every row has an X (faint, solid on the row's hover); a middle click closes the row too, Shift stops.
  The menu stays open, and a closed row stays in place, struck through, until the pointer leaves the menu, so the
  next click does not land on the row that moved up.
- **Picking several.** As the tree: Ctrl+click picks or drops a row, Shift+click picks the range from the last
  Ctrl+clicked row (with none, that row alone, and the range starts there next), Ctrl+click on a worktree's head picks its tabs. A plain click still shows the tab and closes the
  menu. X or a middle click on a picked row ends every picked one; on another row, that row alone. Ctrl+Shift+W / Q
  end the picked tabs, else the row under the pointer: `ive.rn` binds them in the `"group-menu"` key scope (the mock
  takes Alt+Shift+W / Q too: a browser keeps the Ctrl ones). A bar at the bottom shows "n selected · Close · Stop". Escape drops the pick, then closes the menu.
- **Not done.** Dragging to pick (Ctrl+middle drag): the rows already drag to reorder, and Shift+click covers ranges.
  Picking on the tab row itself.

## Scheduled commands (in the app since 2026-11-04)

An agent schedules a command for later over MCP: a follow-up once CI finished, a review was answered, a deploy
landed. IVE never runs one by itself: when one comes due it lands in the **Scheduled commands** tab, and the user
ticks what runs. Mock: `schedule.js`, `components/checkouts/scheduled-tab.html`, Settings › Scheduled;
`checkouts.html#tab=scheduled` opens the tab as IVE would start with four missed commands; the Mock menu's
"Scheduled commands" has "Two come due" (while running; send IVE to the background first for the desktop
notification) and "Missed while closed".

- **MCP** (`schedule_command`, `list_scheduled`, `cancel_scheduled`):
  - `schedule_command` takes `name` (the terminal's title), `description` (why, what to check), `at` (RFC 3339 with
    an offset) or `in` (`"2h"`, `"30m"`), and optionally `repeat` (5-field cron, `"0 7 * * 1-5"`).
  - It also takes `project` (the main checkout's path), `branch`, `worktree` (a path; default: the `.ive.toml`
    folder's `<branch, / as ->`), `source_branch` (where a missing branch starts) and `command`. `directory` can
    stand for project and worktree (the agent's own cwd), resolved as `open_terminal` does.
  - It answers `{ id, at }`, with `at` in UTC and local time, so an agent sees what its time meant.
  - The same `name` in the same project replaces the pending one, so a retrying agent does not schedule twice.
  - `list_scheduled` returns pending, due and the last 7 days' history (state, process id, error), so an agent can
    check that its follow-up ran.
- **Kept** in `~/.config/ive/<profile>/schedule.toml` (0600, written whole and renamed), per profile like the rest.
- **Coming due**: IVE checks the wall clock every minute (a sleep would drift across suspend and clock changes).
  - A due command goes to the tab and nothing runs. The tab opens behind the shown one with the attention dot
    (`N commands are due`). In the background, one desktop notification says how many are due and names them;
    a click shows the tab.
  - Missed while IVE was closed: due when it starts ("IVE was closed then"), and the tab is shown.
  - A repeating command that is still due when its next time passes stays one row, with "missed N more times".
- **The tab**, one per window, with `schedule.svg` (the Tasks plugin's New UI stopwatch). Each row has:
  - a checkbox (off at first), the name, `↻ <repeat>` and when it was due;
  - the description;
  - where it runs (`project · ⎇ branch` and the checkout path), or what Run does first;
  - the **whole command**, wrapped and never cut, on the terminal colours;
  - when it was scheduled.
  - All ticks every row that can run. **Run selected** starts each ticked command in a new terminal (always a new
    one), titled with the name; the row moves under **Started**, and a click there shows the terminal. **Skip
    selected**: this time does not run; a repeating command goes on to its next time. Unticked rows stay due.
- **Where it runs**, resolved when Run is pressed:
  1. the checkout with that branch: a worktree, or the main checkout (never checked out anew);
  2. the branch exists, local or on `origin`, but has no worktree: a new worktree in the `.ive.toml` folder;
  3. no such branch: `git fetch origin`, a new branch from `origin/<source_branch>`, then its worktree;
  4. no source branch given, or none on `origin`: the row cannot run;
  5. the project's folder is gone: the row cannot run (red text, its checkbox off). **Remove** puts it in the
     history as failed. A desktop notification says so when it comes due with IVE in the background.
  - A project that exists but is not open opens first, as `open_project`. A hidden worktree is shown again.
- **Settings › Scheduled**:
  - Due (with Review, which shows the tab);
  - Coming: name, repeat, where, when, the description, the command on one line, and **Cancel** (a repeating
    one with every later time);
  - Last 7 days: started (a click shows its terminal while it lives), skipped, failed (with why), cancelled;
  - "Saved to …schedule.toml".
- **The terminal** gets `IVE_SCHEDULE_ID`, `IVE_SCHEDULE_NAME` and `IVE_SCHEDULE_DESCRIPTION`. An agent's follow-up
  is usually `claude --resume <session> "<what to check>"`: the same conversation goes on.
- **Bounds**: 100 pending at most; `at` within a year; name 80 characters, description 2000, command 8000;
  `repeat` no more often than every 15 minutes. A request outside them is refused, with the value that broke it.
- **Always run this one** (a repeating command's row): ticked when it runs, it keeps that exact command as allowed.
  - Its later times start unasked, behind the shown tab. Its terminal calls for the user as a program in it would:
    the dot and the bell, and while IVE is in the background a desktop notification whose click shows it.
  - The history marks it `started, unasked`.
  - An agent replacing the command (same name) drops the permission: the next time comes to the tab again. So does
    a target that cannot run (a lost project).
  - Settings › Scheduled shows `runs unasked` on it, and **Ask again** takes the permission back.
  - Kept in `schedule.toml` as the allowed command's text, compared whole.
- **In the app** (spec `docs/superpowers/specs/2026-11-04-scheduled-commands-design.md`): the cron shows as written
  (`↻ 0 7 * * 1-5`), not in words. The terminal's first title is the name, until the shell sets its own.
- **Open points**: whether the tree should mark a worktree with something coming; the cron in words.

## Group runs (a proposal, `groups.js`)

One configuration that starts several runs together, e.g. a backend and its frontend:

```toml
[group.stack]
name = "Misc app + web"
runs = ["app", "web"]          # run configurations of the same .run.toml
```

- Running it starts every member side by side, each after its own `before` steps (those stay rows of their own).
  A member already running restarts. Missing values are asked once, for all members, in the Run `<name>` tab.
- **Processes**: the group is one row with its members under it (its chevron folds them), after the terminals and
  before the other runs. Its state adds up the members': `● 2 running`, `… starting · 1 of 2 running`,
  `● 1 of 2 running`, `● 1 of 2 running · ✕ web exited 1`, `✕ web exited 1`, `■ stopped`. On hover it offers Restart all and
  Stop all while a member is live, and Start all and Remove once none is. A member row keeps a run's own Restart and Stop,
  which act on that member alone.
- **Run configurations tab**: the group is a configuration row (`run-config.svg`), its command the members'
  names joined by ` + `, with ▷ Run all.
- **What a click opens**, picked in the Mock menu's "Group run" (`#tab=group&glook=switch|stack|tabs`):
  - *One tab, switcher* (leading): a group tab with sub-tabs, one per member (run icon, name, state dot; the
    editor tab chip a step smaller), the shown member's output below. A member row opens the tab on its sub-tab,
    and the shown sub-tab's row is selected along with the group's row.
  - *One tab, stacked*: every member's output, one above the other, each under its name, state and command.
  - *A tab per member*: no group tab; the group row only folds, a member row opens that run's own tab.
- The group tab is output only, as a run's tab is: Restart and Stop stay on the rows.
- **Hub**: the group is a run configuration there; its state is the group's, and Enter shows it while a member runs,
  else starts it.
- **Open point**: a member started on its own while the group's row is there shows under the group (the mock does
  so: a member is the latest run of its configuration), or as a run of its own.

## Removed during the design (do not implement)

Layouts 1–3 (git on rows, git folder, git tab) · title bar and its run widget · terminal icon
in the top bar · pins/stars · run configurations, databases and scratches in the tree ·
global scratches · branch-linked scratches and their auto-archive · pull requests / CI ·
worktree colour dots (tree, tabs, cards' dot) · change counts and ahead/behind in the tree ·
branch badge on tabs · overview header (icon, name, path, "N running") · "New Claude Code"
actions · Stop button inside the run tab · run configurations as `<module>/.ive/run/*.toml`, personal run
configurations, and the worktree overview's Run configurations tab (filter, kind chips, module groups, "changed
here"): replaced by one `.run.toml` per folder and its `@run` in the tree (dropped 2026-10-20: runs are in Processes) · a ▶ at a
run-configuration folder's right end: the run badge on its icon instead · the missing-values form inside the folder
overview, and as a prompt over the window: a values tab instead · `@processes` under `@run` and run rows apart from
their configurations (definitions with their command, runs with their status, one step left): one row per
configuration carrying its run instead · `@hidden` chip variants (the same chip, an outline, text only) · Settings'
Editor › Color Scheme pages (read-only once colours moved to `init.rn`) · where a tab belongs, tried in `ident.js`: a
favicon beside the file icon (two icons in a tab), worktree dots, an underline on every worktree tab, groups per
worktree, worktree labels on same-named tabs only, project grouping in the hub.

## Open points

- Worktree colour still appears on worktree cards (left stripe) and the overview's section underline.
- A dark favicon is hard to see as a badge on the dark theme.
- "● N running" remains on the project tree row and worktree cards.
- Databases: IntelliJ's toolbar and "1 of N" database counts are not mocked.
- Attention: a key to show the process waiting longest; a Settings switch for desktop notifications; whether
  silence after output (tmux `monitor-silence`) should count, for programs that send nothing.

## Code view: diffs, editing, saving

Added 2026-10-22, from `docs/superpowers/specs/2026-10-22-codeview-crate-design.md` (the `codeview` crate). Code is in
`checkouts.js` (tokeniser, `diffRows`, `sideRows`, saving states), `components/checkouts/diff-lines.html` and
`savebar.html`; colours are the `--syn-*` tokens in `mock.css`.

- **Diff layouts.** Diff tabs and commit tabs have an Inline | Side by side toggle in their header. Side by side shows the
  old text left and the new right in one vertical scroll, with line numbers per side; removed lines are red-tinted on the
  left, added lines green-tinted on the right. A run of removed lines is paired line by line with the added lines that
  follow it; the shorter side gets empty filler cells. Hunk headers and file headers span both sides. The layout is per
  tab; a newly opened diff or commit tab starts with the layout last toggled (`diffLayout`, kept in the hash as `dl=side`).
- **Colours.** Code is coloured in diffs (both layouts) and in the editor: keywords, strings, comments, types and numbers.
  The app's theme has no syntax colours in the mock's source, so `mock.css` defines a plausible set (`--syn-kw`,
  `--syn-str`, `--syn-com`, `--syn-type`, `--syn-num`, dark and light). In a diff the old side (context and removed rows)
  and the new side (context and added rows) are tokenised separately, so a removed row has the old file's colours.
- **Files over 8 MiB** show without colours (the `codeview` highlight limit); the status line says "over 8 MiB: no
  colours". The 10M-line file in `index.html` shows the same note.
- **Editing and saving, no Ctrl+S.** File tabs and scratches are editable (a transparent textarea over the coloured lines);
  there is no dirty marker. A muted "saving…" shows while typing and clears about 0.5 s after the last key.
- **Conflict.** "<file> changed on disk" with Reload and Overwrite; for a file over 8 MiB only Reload.
- **Error.** "cannot save <file>: Permission denied"; the edits are kept and saving is retried after the next pause.
- **Close without saving.** Closing a tab whose save failed or conflicts does not close it: its bar adds "Close without
  saving (edits are lost)", which does.
- Mock-only: the Mock menu (dock icon by Settings) puts the shown file, scratch or uncommitted diff tab in the conflict,
  large-file conflict or error state, or clears it (hash: `save=disk|big|error`, `closing=1`, read but not written).
- **Editable uncommitted diff.** In a single-file diff of uncommitted changes the new side (context and added rows, right
  side in Side by side) is editable (a caret, one line per row). Commit tabs, Since base diffs and the hub preview are
  read-only: no caret, "read-only" in the header.

## Markdown: Text | Rendered

A proposal, added 2026-10-26. Code is `renderMarkdown` in `checkouts.js`, `components/checkouts/markdown-view.html` and
the `.md` styles in `checkouts.css`.

- **Where.** Markdown files (`.md`, `.markdown`) and Markdown scratches get a Text | Rendered pill floating at the top
  right of the text, where Ctrl+F's bar floats and in the same box. It is always there; while the find bar is open the
  bar takes its place, and Esc brings the pill back. No header line is added (a scratch keeps its own).
- **Text** is the editor as now: coloured source, editable, saved as you type.
- **Rendered** shows the document formatted, read-only: headings, paragraphs, lists (nested, `[ ]`/`[x]` tasks as
  greyed checkboxes), quotes, rules, pipe tables, fenced code coloured like the editor, inline code, bold, italic,
  links. UI font, 14 px. All of it selects like a web page, across blocks; Ctrl+C copies the visible text.
- **Width.** In Rendered the pill adds Normal | Wide: Normal is a column of at most 760 px centred in the tab, Wide
  takes the tab's full width. One choice for every Markdown tab, remembered (`markdownWidth`, hash `mdw=wide`).
  A code block or table wider than that scrolls sideways on its own; the page does not.
- **Copy on code blocks.** Each code block has a Copy button in its top right corner, shown while the mouse is over
  the block (as on GitHub): it copies the block's code as written, and says "Copied" for 1.5 s, shown meanwhile.
- **Per tab, remembered.** The view is per tab; a Markdown tab opened later starts with the view last picked
  (`markdownView`, hash `md=rendered`), as diff tabs do with their layout. Ctrl+Shift+M
  (Cmd+Shift+M; `ive.rn`: `#{ key: "m", mods: "SECONDARY|SHIFT", action: act::ToggleMarkdownView, scope: "editor" }`)
  switches the shown tab. Not Ctrl+Shift+V: that is the terminal's paste on Linux, and a habitual paste in Text would
  switch the view instead.
- The save bars (conflict, error) show above either view.
- **Ctrl+F** (find.js, as in Text) works in Rendered too: it searches the visible text, so `**Rust**` is found as
  "Rust" and markup is not; matches are marked, stepped with Enter, F3 and ▲ ▼, and shown on the strip by the scrollbar.
  The bar stays open with its query across Text | Rendered, searching the view shown. Esc in Rendered leaves no caret.
- Not mocked: images, HTML blocks, footnotes, Mermaid/DOT diagrams in fences, scroll sync between the views, links
  opening (a relative link could open that file in a tab).
