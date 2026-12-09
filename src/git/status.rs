use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, LazyLock, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use git2::{Index, Oid, Repository, Status, StatusEntry, StatusOptions, Statuses};

use super::repo::{self, GitError};
use super::types::{GitPath, Mark, failed};

/// A path that differs between HEAD and the work tree, staged or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub mark: Mark,
    pub path: GitPath,
    /// the name before a rename
    pub old_path: Option<GitPath>,
}

/// The checkout's uncommitted changes, untracked files included, sorted by path. A nested repository or
/// checkout (a worktree under `.claude/worktrees` that git does not ignore) is one untracked folder row.
#[cfg(test)]
pub fn changes(dir: &Path) -> Result<Vec<Change>, GitError> {
    read(dir).map(|read| Arc::unwrap_or_clone(read.changes))
}

fn change(entry: &StatusEntry<'_>) -> Option<Change> {
    let mark = mark(entry.status())?;
    let staged = entry.head_to_index();
    let unstaged = entry.index_to_workdir();
    // `entry.path()` is the old name of a rename; the new name is on the newest side
    let path = unstaged.as_ref().or(staged.as_ref()).and_then(|delta| delta.new_file().path_bytes()).unwrap_or(entry.path_bytes());
    let old = staged.as_ref().or(unstaged.as_ref()).and_then(|delta| delta.old_file().path_bytes());
    let old_path = old.filter(|old| mark == Mark::Renamed && *old != path).map(GitPath::from_bytes);
    Some(Change { mark, path: GitPath::from_bytes(path), old_path })
}

/// What the file tree draws from git, by path relative to the checkout: each changed file's mark, the folders git
/// does not track (everything in them is unversioned), and what git ignores. A folder git ignores or does not track
/// is one entry, never its contents.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeStatus {
    pub marks: HashMap<PathBuf, Mark>,
    pub untracked: HashSet<PathBuf>,
    pub ignored: HashSet<PathBuf>,
}

/// The checkout's [`TreeStatus`].
#[cfg(test)]
pub fn tree_status(dir: &Path) -> Result<TreeStatus, GitError> {
    read(dir).map(|read| Arc::unwrap_or_clone(read.tree))
}

/// A checkout's status, read once for every view showing it: the changes, untracked files one by one, and the
/// file tree's [`TreeStatus`].
#[derive(Debug, Clone)]
pub struct StatusRead {
    pub changes: Arc<Vec<Change>>,
    pub tree: Arc<TreeStatus>,
}

/// Reads [`StatusRead`]: untracked folders are walked, ignored ones are one entry each.
#[tracing::instrument(level = "debug", name = "git_status", skip_all, fields(dir = %dir.display()))]
pub fn read(dir: &Path) -> Result<StatusRead, GitError> {
    let fail = failed("read the changes", dir);
    let repo = repo::open(dir)?;
    let statuses = statuses_with_renames(&repo).map_err(&fail)?;
    let mut changes = Vec::new();
    let mut ignored = Vec::new();
    for entry in statuses.iter() {
        if entry.status().is_ignored() {
            ignored.push(relative_path(entry.path_bytes()));
        } else if let Some(change) = change(&entry) {
            changes.push(change);
        }
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    let index = repo.index().map_err(&fail)?;
    ignored.extend(ignored_in_tracked_folders(&repo, &index).map_err(&fail)?);
    let tree = tree_of(&changes, ignored, &index);
    Ok(StatusRead { changes: Arc::new(changes), tree: Arc::new(tree) })
}

/// The most deleted × added pairs a rename search compares by content, staged and unstaged each; past it a rename
/// shows as a deletion and an addition. Each pair costs comparing two files' fingerprints: 744 deleted files against
/// 4,700 untracked ones took libgit2 ~30 s, which `git status` avoids by not pairing untracked files at all.
const MAX_RENAME_PAIRS: usize = 50_000;

/// The statuses, with renames found on each side (staged, unstaged) that has from 1 to [`MAX_RENAME_PAIRS`] pairs.
/// A side's pairs are counted from a read without renames, which serves as it is when neither side qualifies.
fn statuses_with_renames(repo: &Repository) -> Result<Statuses<'_>, git2::Error> {
    let plain = repo.statuses(Some(&mut status_options()))?;
    let affordable = |pairs: usize| (1..=MAX_RENAME_PAIRS).contains(&pairs);
    let staged = affordable(rename_pairs(&plain, Status::INDEX_DELETED, Status::INDEX_NEW));
    let unstaged = affordable(rename_pairs(&plain, Status::WT_DELETED, Status::WT_NEW));
    if staged || unstaged {
        let mut options = status_options();
        options.renames_head_to_index(staged).renames_index_to_workdir(unstaged);
        return repo.statuses(Some(&mut options));
    }
    Ok(plain)
}

/// Untracked folders walked, ignored ones one entry each, no renames.
fn status_options() -> StatusOptions {
    let mut options = StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(true)
        .recurse_ignored_dirs(false)
        .exclude_submodules(true);
    options
}

/// How many (deleted, added) pairs a rename search on one side would compare.
fn rename_pairs(statuses: &Statuses<'_>, deleted: Status, added: Status) -> usize {
    let count = |wanted: Status| statuses.iter().filter(|entry| entry.status().intersects(wanted)).count();
    count(deleted).saturating_mul(count(added))
}

/// What git ignores inside the ignored folders the index has files in: a status that does not walk ignored folders
/// leaves them out entirely (libgit2 1.9), and walking every ignored folder would walk `target`.
fn ignored_in_tracked_folders(repo: &Repository, index: &Index) -> Result<Vec<PathBuf>, git2::Error> {
    let folders = ignored_tracked_folders(repo, index)?;
    if folders.is_empty() {
        return Ok(Vec::new());
    }
    let mut options = StatusOptions::new();
    options.include_ignored(true).recurse_ignored_dirs(true).exclude_submodules(true).disable_pathspec_match(true);
    for folder in folders {
        options.pathspec(folder);
    }
    let statuses = repo.statuses(Some(&mut options))?;
    Ok(statuses.iter().filter(|entry| entry.status().is_ignored()).map(|entry| relative_path(entry.path_bytes())).collect())
}

/// The topmost folders git ignores that the index has files in.
fn ignored_tracked_folders(repo: &Repository, index: &Index) -> Result<Vec<PathBuf>, git2::Error> {
    let mut known = HashMap::new();
    let mut found: Vec<PathBuf> = Vec::new();
    for entry in index.iter() {
        let path = relative_path(&entry.path);
        // the index is sorted, so the files below a found folder follow it
        if found.last().is_some_and(|folder| path.starts_with(folder)) {
            continue;
        }
        found.extend(topmost_ignored_folder(repo, &path, &mut known)?);
    }
    Ok(found)
}

/// `path`'s topmost folder git ignores; `known` keeps the answers by folder.
fn topmost_ignored_folder(repo: &Repository, path: &Path, known: &mut HashMap<PathBuf, bool>) -> Result<Option<PathBuf>, git2::Error> {
    for folder in folders_of(path).rev() {
        let ignored = match known.get(folder) {
            Some(ignored) => *ignored,
            // the trailing `/` makes git match the folder patterns (`docs/`)
            None => *known.entry(folder.to_path_buf()).or_insert(repo.is_path_ignored(folder.join(""))?),
        };
        if ignored {
            return Ok(Some(folder.to_path_buf()));
        }
    }
    Ok(None)
}

/// The tree's view of a walked status, as a status that does not walk untracked folders reports it: a folder the
/// index has nothing in is one untracked entry when something untracked is in it, else one ignored entry.
fn tree_of(changes: &[Change], ignored: Vec<PathBuf>, index: &Index) -> TreeStatus {
    let mut tracked = TrackedFolders { index, known: HashMap::new() };
    let mut status = TreeStatus::default();
    let mut holding_untracked: HashSet<PathBuf> = HashSet::new();
    for change in changes {
        let path = relative_path(change.path.as_bytes());
        if change.mark != Mark::Untracked {
            status.marks.insert(path, change.mark);
            continue;
        }
        holding_untracked.extend(folders_of(&path).map(Path::to_path_buf));
        match (tracked.topmost_untracked(&path, |_| true), change.path.is_folder()) {
            (Some(folder), _) => status.untracked.insert(folder),
            (None, true) => status.untracked.insert(path),
            (None, false) => status.marks.insert(path, Mark::Untracked).is_none(),
        };
    }
    for path in ignored {
        if folders_of(&path).any(|folder| status.untracked.contains(folder)) {
            continue;
        }
        let folder = tracked.topmost_untracked(&path, |folder| !holding_untracked.contains(folder));
        status.ignored.insert(folder.unwrap_or(path));
    }
    status
}

/// `path`'s folders, the topmost last; without the checkout itself.
fn folders_of(path: &Path) -> impl DoubleEndedIterator<Item = &Path> {
    let folders: Vec<&Path> = path.ancestors().skip(1).filter(|folder| !folder.as_os_str().is_empty()).collect();
    folders.into_iter()
}

/// Whether the index has anything under a folder, asked once per folder.
struct TrackedFolders<'a> {
    index: &'a Index,
    known: HashMap<PathBuf, bool>,
}

impl TrackedFolders<'_> {
    /// The topmost folder of `path` that the index has nothing in and `also` accepts, as git meets it walking down.
    fn topmost_untracked(&mut self, path: &Path, also: impl Fn(&Path) -> bool) -> Option<PathBuf> {
        let found = folders_of(path).rev().find(|folder| also(folder) && !self.has_tracked(folder));
        found.map(Path::to_path_buf)
    }

    fn has_tracked(&mut self, folder: &Path) -> bool {
        let index = self.index;
        *self.known.entry(folder.to_path_buf()).or_insert_with(|| {
            let mut prefix = git_bytes(folder);
            prefix.push(b'/');
            index.find_prefix(prefix).is_ok()
        })
    }
}

/// How long a read serves the readers that accept it.
const KEEP_READS: Duration = Duration::from_secs(10);

/// A read taking this long rests its checkout: it serves every reader until [`SLOW_READ_REST`] times its length has
/// passed after it ended, at most [`MAX_REST`]. Polling a checkout whose status takes 30 s would otherwise keep a
/// core busy for as long as it is shown.
const SLOW_READ: Duration = Duration::from_secs(1);
const SLOW_READ_REST: u32 = 4;
const MAX_REST: Duration = Duration::from_secs(300);

#[derive(Clone)]
struct SharedRead {
    started: Instant,
    result: Arc<OnceLock<Result<StatusRead, GitError>>>,
    /// set when the read ends: until when it serves readers that want a newer one
    rest_until: Arc<OnceLock<Instant>>,
}

impl SharedRead {
    fn start(now: Instant) -> Self {
        Self { started: now, result: Arc::new(OnceLock::new()), rest_until: Arc::new(OnceLock::new()) }
    }

    /// Reads `dir` for the readers waiting on it.
    fn run(&self, dir: &Path) {
        let read = std::panic::catch_unwind(|| {
            let _slot = ReadSlot::take();
            // measured from here: waiting for a slot is not a slow read
            let began = Instant::now();
            // taken before the read: a change during it leaves the stamp behind, so the read is not reused
            let stamp = stamp_of(dir);
            let read = read(dir);
            keep(dir, stamp, &read);
            let _ = self.rest_until.set(rest_until(began, Instant::now()));
            read
        });
        let failed = || Err(GitError { operation: "read the changes".to_owned(), dir: dir.to_path_buf(), message: "the read panicked".to_owned() });
        // waiting readers get an error rather than waiting forever
        let _ = self.result.set(read.as_ref().map_or_else(|_| failed(), Clone::clone));
        if let Err(panic) = read {
            std::panic::resume_unwind(panic);
        }
    }

    /// Whether a reader wanting a read started at or after `since` takes this one.
    fn serves(&self, since: Instant, now: Instant) -> bool {
        self.started >= since || self.is_resting(now)
    }

    fn is_kept(&self, now: Instant) -> bool {
        now.duration_since(self.started) < KEEP_READS || self.is_resting(now)
    }

    fn is_resting(&self, now: Instant) -> bool {
        self.rest_until.get().is_some_and(|until| now < *until)
    }
}

/// When a read that ran from `started` to `ended` stops serving readers that want a newer one.
fn rest_until(started: Instant, ended: Instant) -> Instant {
    let took = ended.duration_since(started);
    if took < SLOW_READ {
        return ended;
    }
    ended + (took * SLOW_READ_REST).min(MAX_REST)
}

static READS: LazyLock<Mutex<HashMap<PathBuf, SharedRead>>> = LazyLock::new(Mutex::default);

/// Reads running at once. On Windows libgit2 takes seconds per read of a large checkout, most of it in the
/// kernel, and a read per worktree at once kept every core busy; two finish hardly later.
const MAX_READS: usize = 2;

static RUNNING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// One of the [`MAX_READS`] reads allowed at once, given back when dropped.
struct ReadSlot;

impl ReadSlot {
    /// Waits until fewer than [`MAX_READS`] reads run.
    fn take() -> Self {
        let (running, freed) = &RUNNING;
        let mut running = freed.wait_while(running.lock().unwrap_or_else(PoisonError::into_inner), |running| *running >= MAX_READS).unwrap_or_else(PoisonError::into_inner);
        *running += 1;
        Self
    }
}

impl Drop for ReadSlot {
    fn drop(&mut self) {
        let (running, freed) = &RUNNING;
        *running.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        freed.notify_one();
    }
}

/// What git itself keeps of a checkout's status: the commit HEAD names, and when its index was written and how
/// long it is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct GitStamp {
    head: Option<Oid>,
    index: Option<(SystemTime, u64)>,
}

/// `dir`'s stamp now; `None` when its repository cannot be opened.
fn stamp_of(dir: &Path) -> Option<GitStamp> {
    let repo = repo::open(dir).ok()?;
    let head = repo.head().ok().and_then(|head| head.target());
    let index = std::fs::metadata(repo.path().join("index")).ok().and_then(|index| Some((index.modified().ok()?, index.len())));
    Some(GitStamp { head, index })
}

/// Each checkout's last read with the stamp it started at. A removed worktree's stays: one small entry.
static KEPT: LazyLock<Mutex<HashMap<PathBuf, (GitStamp, StatusRead)>>> = LazyLock::new(Mutex::default);

fn kept(dir: &Path, stamp: &GitStamp) -> Option<StatusRead> {
    let kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.get(dir).filter(|(at, _)| at == stamp).map(|(_, read)| read.clone())
}

fn keep(dir: &Path, stamp: Option<GitStamp>, read: &Result<StatusRead, GitError>) {
    if let (Some(stamp), Ok(read)) = (stamp, read) {
        KEPT.lock().unwrap_or_else(PoisonError::into_inner).insert(dir.to_path_buf(), (stamp, read.clone()));
    }
}

/// `dir`'s status after something changed in its repository's git dir: its last read while its HEAD and its index
/// are as that read found them (another worktree's commit, a fetch, a `git status` that wrote nothing new), else as
/// [`shared`]. Edits made since that read are not in a reused one; file events and polling read those.
pub fn after_git_change(dir: &Path, since: Instant) -> Result<StatusRead, GitError> {
    match stamp_of(dir).and_then(|stamp| kept(dir, &stamp)) {
        Some(read) => Ok(read),
        None => shared(dir, since),
    }
}

/// `dir`'s status from a read that started at or after `since`, waiting for one in progress; otherwise reads it,
/// [`MAX_READS`] at a time. After a slow read (see [`SLOW_READ`]) that read serves every reader for a while instead.
/// The tree, its git folders, the hub and the project's row each want a checkout's status
/// after the same change, and on the atlassian monorepo each read takes ~130 ms (seconds on Windows).
pub fn shared(dir: &Path, since: Instant) -> Result<StatusRead, GitError> {
    let (read, mine) = claim(dir, since);
    if mine {
        read.run(dir);
    }
    read.result.wait().clone()
}

/// The read to share, and whether the caller starts it.
fn claim(dir: &Path, since: Instant) -> (SharedRead, bool) {
    let mut reads = READS.lock().unwrap_or_else(PoisonError::into_inner);
    let now = Instant::now();
    reads.retain(|_, read| read.is_kept(now));
    if let Some(read) = reads.get(dir).filter(|read| read.serves(since, now)) {
        return (read.clone(), false);
    }
    let read = SharedRead::start(now);
    reads.insert(dir.to_path_buf(), read.clone());
    (read, true)
}

/// git's path bytes as a relative path, without the `/` git puts after a folder.
#[cfg(unix)]
pub(crate) fn relative_path(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    let bytes = bytes.strip_suffix(b"/").unwrap_or(bytes);
    PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
}

/// libgit2 keeps paths in UTF-8 on Windows, with `/` between folders.
#[cfg(windows)]
pub(crate) fn relative_path(bytes: &[u8]) -> PathBuf {
    let bytes = bytes.strip_suffix(b"/").unwrap_or(bytes);
    PathBuf::from(String::from_utf8_lossy(bytes).replace('/', "\\"))
}

/// A relative path as git's index names it.
#[cfg(unix)]
fn git_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(windows)]
fn git_bytes(path: &Path) -> Vec<u8> {
    path.to_string_lossy().replace('\\', "/").into_bytes()
}

/// `None` for entries that are not changes (current, ignored, unreadable).
fn mark(status: Status) -> Option<Mark> {
    if status.is_conflicted() {
        return Some(Mark::Conflicted);
    }
    if status.intersects(Status::INDEX_RENAMED | Status::WT_RENAMED) {
        return Some(Mark::Renamed);
    }
    if status.intersects(Status::INDEX_TYPECHANGE | Status::WT_TYPECHANGE) {
        return Some(Mark::TypeChange);
    }
    if status.is_wt_new() {
        return Some(Mark::Untracked);
    }
    if status.is_index_new() {
        return Some(Mark::Added);
    }
    if status.intersects(Status::INDEX_DELETED | Status::WT_DELETED) {
        return Some(Mark::Deleted);
    }
    status.intersects(Status::INDEX_MODIFIED | Status::WT_MODIFIED).then_some(Mark::Modified)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::testing::{TestRepo, add_worktree};

    fn marks(changes: &[Change]) -> Vec<(&'static str, String)> {
        changes.iter().map(|change| (change.mark.letter(), change.path.display())).collect()
    }

    #[test]
    fn should_list_modified_added_deleted_and_untracked_changes() {
        // given
        let repo = TestRepo::init();
        repo.write("a.txt", "a\n");
        repo.write("b.txt", "b\n");
        repo.commit("first");
        repo.write("a.txt", "a changed\n");
        repo.remove("b.txt");
        repo.write("new.txt", "staged\n");
        repo.stage("new.txt");
        repo.write("new folder/x.txt", "untracked\n");
        repo.write_bytes(Path::new("data.bin"), &[0, 1, 2, 0]);

        // when
        let changes = changes(repo.path()).expect("changes");

        // then
        assert_eq!(marks(&changes), [
            ("M", "a.txt".to_owned()),
            ("D", "b.txt".to_owned()),
            ("?", "data.bin".to_owned()),
            ("?", "new folder/x.txt".to_owned()),
            ("A", "new.txt".to_owned()),
        ]);
    }

    #[test]
    fn should_report_renames_with_both_names_staged_or_not() {
        // given
        let repo = TestRepo::init();
        let text = "line 1\nline 2\nline 3\nline 4\nline 5\n";
        repo.write("staged.txt", text);
        repo.write("unstaged.txt", &text.replace("line", "row"));
        repo.commit("first");
        repo.rename("staged.txt", "staged-new.txt");
        repo.stage_all();
        repo.rename("unstaged.txt", "unstaged-new.txt");

        // when
        let changes = changes(repo.path()).expect("changes");

        // then
        let renames: Vec<_> = changes
            .iter()
            .map(|change| (change.mark, change.path.display(), change.old_path.as_ref().map(GitPath::display)))
            .collect();
        assert_eq!(renames, [
            (Mark::Renamed, "staged-new.txt".to_owned(), Some("staged.txt".to_owned())),
            (Mark::Renamed, "unstaged-new.txt".to_owned(), Some("unstaged.txt".to_owned())),
        ]);
    }

    #[test]
    fn should_report_ignored_folder_without_its_contents() {
        // given
        let repo = TestRepo::init();
        repo.write(".gitignore", "target/\n*.log\n");
        repo.commit("first");
        repo.write("target/a/b.class", "x\n");
        repo.write("target/c.class", "x\n");
        repo.write("debug.log", "x\n");

        // when
        let status = tree_status(repo.path()).expect("status");

        // then
        assert_eq!(status.ignored, HashSet::from([PathBuf::from("target"), PathBuf::from("debug.log")]));
    }

    #[test]
    fn should_report_untracked_folder_without_its_contents() {
        // given
        let repo = TestRepo::init();
        repo.write("a.txt", "a\n");
        repo.commit("first");
        repo.write("node_modules/left-pad/index.js", "x\n");
        repo.write("node_modules/b.js", "x\n");
        repo.write("notes.txt", "x\n");

        // when
        let status = tree_status(repo.path()).expect("status");

        // then
        assert_eq!(status.untracked, HashSet::from([PathBuf::from("node_modules")]));
        let marks: Vec<String> = status.marks.keys().map(|path| path.display().to_string()).collect();
        assert_eq!(marks, ["notes.txt"]);
    }

    #[test]
    fn should_share_a_read_started_since_the_caller_asked_and_read_again_for_a_later_one() {
        // given
        let repo = TestRepo::init();
        repo.write("a.txt", "a\n");
        repo.commit("first");
        let asked = Instant::now();
        let first = shared(repo.path(), asked).expect("first read");

        // when
        repo.write("b.txt", "b\n");
        let shared_read = shared(repo.path(), asked).expect("shared read");
        let fresh = shared(repo.path(), Instant::now()).expect("fresh read");

        // then
        assert!(Arc::ptr_eq(&first.changes, &shared_read.changes));
        assert_eq!((first.changes.len(), marks(&fresh.changes)), (0, vec![("?", "b.txt".to_owned())]));
    }

    #[test]
    fn should_report_deletions_and_additions_beyond_the_rename_pair_limit() {
        // given: 224 × 224 pairs, just over the limit, each moved file an exact rename
        let repo = TestRepo::init();
        let moved = 224;
        for file in 0..moved {
            repo.write(&format!("old/{file}.txt"), &format!("file {file}\n"));
        }
        repo.commit("first");
        for file in 0..moved {
            repo.rename(&format!("old/{file}.txt"), &format!("new-{file}.txt"));
        }

        // when
        let changes = changes(repo.path()).expect("changes");

        // then
        let count = |mark: Mark| changes.iter().filter(|change| change.mark == mark).count();
        assert_eq!((count(Mark::Deleted), count(Mark::Untracked), count(Mark::Renamed)), (moved, moved, 0));
    }

    #[test]
    fn should_rest_a_slow_read_four_times_its_length_and_a_fast_one_not_at_all() {
        // given
        let started = Instant::now();
        let (slow, fast, very_slow) = (Duration::from_secs(30), Duration::from_millis(200), Duration::from_secs(600));

        // when
        let rests = [slow, fast, very_slow].map(|took| rest_until(started, started + took).duration_since(started + took));

        // then
        assert_eq!(rests, [Duration::from_secs(120), Duration::ZERO, MAX_REST]);
    }

    #[test]
    fn should_serve_a_resting_read_to_a_reader_wanting_a_newer_one_until_the_rest_ends() {
        // given
        let started = Instant::now();
        let read = SharedRead::start(started);
        let ended = started + Duration::from_secs(30);
        read.rest_until.set(rest_until(started, ended)).expect("first end");

        // when
        let during = read.serves(ended, ended + Duration::from_secs(60));
        let after = read.serves(ended, ended + Duration::from_secs(121));

        // then
        assert_eq!((during, after), (true, false));
    }

    #[test]
    fn should_report_a_folder_holding_only_ignored_files_as_ignored() {
        // given
        let repo = TestRepo::init();
        repo.write(".gitignore", "*.cache\n");
        repo.write("src/a.txt", "a\n");
        repo.commit("first");
        repo.write("build/out/x.cache", "x\n");
        repo.write("src/y.cache", "y\n");

        // when
        let status = tree_status(repo.path()).expect("status");

        // then
        assert_eq!(status.ignored, HashSet::from([PathBuf::from("build"), PathBuf::from("src/y.cache")]));
    }

    #[test]
    fn should_report_ignored_files_of_an_ignored_folder_holding_tracked_files() {
        // given
        let repo = TestRepo::init();
        repo.write(".gitignore", "/docs\n");
        repo.write("docs/kept.md", "kept\n");
        repo.stage("docs/kept.md");
        repo.commit("first");
        repo.write("docs/notes.md", "notes\n");
        repo.write("docs/build/out/x.txt", "x\n");

        // when
        let status = tree_status(repo.path()).expect("status");

        // then
        assert_eq!(status.ignored, HashSet::from([PathBuf::from("docs/notes.md"), PathBuf::from("docs/build")]));
    }

    #[test]
    fn should_report_the_topmost_untracked_folder_inside_a_tracked_one_and_not_what_it_ignores() {
        // given
        let repo = TestRepo::init();
        repo.write(".gitignore", "*.log\n");
        repo.write("src/a.txt", "a\n");
        repo.commit("first");
        repo.write("src/new/deep/b.txt", "b\n");
        repo.write("src/new/c.log", "c\n");

        // when
        let status = tree_status(repo.path()).expect("status");

        // then
        assert_eq!((status.untracked, status.ignored, status.marks.len()), (HashSet::from([PathBuf::from("src/new")]), HashSet::new(), 0));
    }

    #[test]
    fn should_mark_modified_untracked_and_renamed_files_for_the_tree() {
        // given
        let repo = TestRepo::init();
        repo.write("a.txt", "a\n");
        repo.write("old.txt", "line 1\nline 2\nline 3\n");
        repo.commit("first");
        repo.write("a.txt", "a changed\n");
        repo.write("dir/b.txt", "b\n");
        repo.rename("old.txt", "new.txt");
        repo.stage_all();

        // when
        let status = tree_status(repo.path()).expect("status");

        // then
        let marks: HashMap<_, _> = status.marks.iter().map(|(path, mark)| (crate::paths::slashed(path), *mark)).collect();
        assert_eq!(marks, HashMap::from([
            ("a.txt".to_owned(), Mark::Modified),
            ("dir/b.txt".to_owned(), Mark::Added),
            ("new.txt".to_owned(), Mark::Renamed),
        ]));
    }

    #[test]
    fn should_list_files_of_a_repository_without_commits() {
        // given
        let repo = TestRepo::init();
        repo.write("a.txt", "a\n");

        // when
        let changes = changes(repo.path()).expect("changes");

        // then
        assert_eq!(marks(&changes), [("?", "a.txt".to_owned())]);
    }

    #[test]
    fn should_list_a_nested_checkout_as_one_untracked_folder() {
        // given
        let repo = TestRepo::init();
        repo.write("a.txt", "a\n");
        repo.commit("first");
        let nested = repo.path().join(".claude/worktrees/topic");
        std::fs::create_dir_all(nested.parent().unwrap()).unwrap();
        let worktree = add_worktree(&repo.repo, "topic", &nested);
        std::fs::write(nested.join("inside.txt"), "x\n").unwrap();

        // when
        let changes = changes(repo.path()).expect("changes");

        // then
        assert_eq!(marks(&changes), [("?", ".claude/worktrees/topic/".to_owned())]);
        assert!(changes[0].path.is_folder() && worktree.workdir().is_some());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn should_keep_non_utf8_path_bytes() {
        // given
        use std::os::unix::ffi::OsStrExt;
        let repo = TestRepo::init();
        repo.write_bytes(Path::new(std::ffi::OsStr::from_bytes(b"caf\xe9.txt")), b"x\n");

        // when
        let changes = changes(repo.path()).expect("changes");

        // then
        assert_eq!(changes[0].path.as_bytes(), b"caf\xe9.txt");
    }

    #[cfg(unix)]
    #[test]
    fn should_mark_conflicts_type_changes_and_staged_files_changed_again() {
        // given
        let repo = TestRepo::init();
        repo.write("clash.txt", "base\n");
        repo.write("link.txt", "a file\n");
        repo.commit("base");
        repo.branch("side");
        repo.checkout("side");
        repo.write("clash.txt", "side\n");
        repo.commit("on side");
        repo.checkout("main");
        repo.write("clash.txt", "main\n");
        repo.commit("on main");
        repo.merge_into_work_tree("side");
        repo.remove("link.txt");
        std::os::unix::fs::symlink("clash.txt", repo.path().join("link.txt")).unwrap();
        repo.write("new.txt", "staged\n");
        repo.stage("new.txt");
        repo.write("new.txt", "staged, then changed\n");

        // when
        let changes = changes(repo.path()).expect("changes");

        // then
        assert_eq!(marks(&changes), [("U", "clash.txt".to_owned()), ("T", "link.txt".to_owned()), ("A", "new.txt".to_owned())]);
    }

    #[test]
    fn should_reuse_the_last_read_after_a_git_change_until_head_or_the_index_change() {
        // given
        let repo = TestRepo::init();
        repo.write("a.txt", "a
");
        repo.commit("first");
        let first = shared(repo.path(), Instant::now()).unwrap().changes.len();

        // when
        repo.write("unseen.txt", "git has not seen it
");
        let reused = after_git_change(repo.path(), Instant::now()).unwrap().changes.len();
        repo.stage("unseen.txt");
        let read = after_git_change(repo.path(), Instant::now()).unwrap().changes.len();

        // then
        assert_eq!((first, reused, read), (0, 0, 1));
    }
}
