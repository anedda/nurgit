//! The NurGit engine: runs `git` as a process and reads its output. No dependency on Tauri or the UI,
//! so it can be tested in isolation, on real repositories created on the fly.
//!
//! - `coded`: errors as a stable code plus parameters, translated by the UI
//! - `runner`: launching git with a controlled environment, cancellable
//! - `version`: the version of the git found on the system
//! - `repo`: opening a folder as a repository
//! - `create`: cloning a repository from an address, starting a new one in a folder
//! - `commit`: creating a commit, amending the last one
//! - `content`: the bytes of a file in a commit, in the index or in a conflict stage
//! - `file_diff`: the difference of one file (rows, marks, hunks), made by the engine of `nurgit-diff`
//! - `history`: the commits with their graph and decorations, search, the detail of a commit
//! - `tree`: the files of the working tree, and the text of one of them for a preview
//! - `blame`: for each line of a file at a commit, the commit that last changed it
//! - `refs`: branches, tags, stashes, and cherry-pick, revert and reset of a commit
//! - `remote`: remotes, fetch, pull (fast-forward only), push, deleting on the server
//! - `file_history`: the commits of one file (renames followed), and a file taken back to a version
//! - `reflog`: where `HEAD` has been
//! - `ignore`: a line added to the `.gitignore` of the repository
//! - `launch`: which path to open, and the command lines of a terminal and of the editor
//! - `compare`: two commits compared with each other (the files that differ, and one file's diff)
//! - `merge`: merge, rebase, and continuing or abandoning what stopped on conflicts
//! - `rebase`: the interactive rebase (reorder, reword, squash, fixup, drop)
//! - `conflict`: the blocks of a conflicted file and the choice for each
//! - `lines`: staging, unstaging and discarding by rows or hunks
//! - `stage`: staging, unstaging and discarding whole files
//! - `submodule`: the repositories inside this one: list, download, update, add, remove
//! - `pathbytes`: file names that are not UTF-8, carried as strings and restored exactly
//! - `status`: `git status --porcelain=v2` read into files grouped by state

pub(crate) mod activity;
pub(crate) mod analysis;
pub(crate) mod blame;
pub(crate) mod coded;
pub(crate) mod commit;
pub(crate) mod commit_tree;
pub(crate) mod compare;
pub(crate) mod conflict;
pub(crate) mod contains;
pub(crate) mod content;
pub(crate) mod create;
pub(crate) mod difftool;
pub(crate) mod file_diff;
pub(crate) mod file_history;
pub(crate) mod history;
pub(crate) mod identity;
pub(crate) mod ignore;
pub(crate) mod launch;
pub(crate) mod lines;
pub(crate) mod merge;
pub mod pathbytes;
pub(crate) mod rebase;
pub(crate) mod redact;
pub(crate) mod reflog;
pub(crate) mod refs;
pub(crate) mod remote;
pub(crate) mod repo;
pub(crate) mod runner;
pub(crate) mod stage;
pub(crate) mod status;
pub(crate) mod submodule;
pub(crate) mod tree;
pub(crate) mod version;

pub use activity::{set_observer, CommandEvent};
pub use analysis::{
    complexity, conventional_type, health_report, hygiene_report, is_fix, is_generated,
    is_generic_message, language_of, name_problems, overview, process_report, size_report,
    AuthorStat, BadName, BigFile, BranchState, CaseGroup, CleanBranch, Coupling, CouplingKind,
    EolCounts, FixMonth, FolderRisk, FolderSize, GoneBranch, HealthQuery, HealthReport, Hotspot,
    HygieneReport, Language, Level, MonthCount, NameProblem, Overview, OverviewQuery,
    ProcessBranch, ProcessQuery, ProcessReport, QuarterSize, SizeQuery, SizeReport, SizeScope,
    Suspect, SuspectReason, TagInfo, TypeCount, CONVENTIONAL_TYPES, MAX_ANALYSED_COMMITS,
    SIZE_LIMITS,
};
pub use blame::{blame, Blame, BlameCommit, BlameLine, MAX_BLAME_LINES};
pub use coded::{Coded, CodedError};
pub use commit::{commit, last_commit_message, recent_commit_messages, CommitResult};
pub use commit_tree::{commit_file, commit_files};
pub use compare::{compare_commits, compare_file_diff, compare_file_diff_with, Comparison};
pub use conflict::{
    read_conflict, resolve_conflict, resolve_whole, Choice, ConflictFile, Resolution, Segment,
};
pub use contains::{refs_containing, Containing, MAX_PER_KIND};
pub use content::read_blob;
pub use create::{clone_repository, init_repository};
pub use difftool::{open_difftool, DiffTarget};
pub use file_diff::{
    file_diff, file_diff_for_path, file_diff_for_path_with, file_diff_with, Area, FileDiff,
    SideInfo, MAX_DIFF_BYTES,
};
pub use file_history::{file_history, restore_file, FileCommit, FileHistory, MAX_FILE_COMMITS};
pub use history::{
    commit_detail, commit_file_diff, commit_file_diff_with, content_oids, load_history,
    CommitDetail, CommitFile, CommitRow, HistoryFilter, HistoryIndex, Person, RefKind, RefLabel,
    Scope, SearchField,
};
pub use identity::{
    read_identity, read_repo_identity, write_identity, write_repo_identity, Identity, RepoIdentity,
};
pub use ignore::{ignore_add, IgnoreAdded, IgnoreScope};
pub use launch::{
    clean_appimage_env, editor_command, existing_path, runs_code, runs_code_on,
    terminal_candidates, terminal_dir, without_appimage_env, Launch,
};
pub use lines::{apply_rows, LineAction};
pub use merge::{
    abort_operation, continue_operation, merge, merge_message, operation, rebase, skip_step,
    MergeMode, Operation, OperationKind, Outcome, PullMode,
};
pub use nurgit_diff::Whitespace;
pub use rebase::{rebase_interactive, rebase_plan, PlanCommit, Step, StepAction};
pub use redact::mask_credentials;
pub use reflog::{reflog, Reflog, ReflogEntry, MAX_REFLOG_ENTRIES};
pub use refs::{
    cherry_pick, cherry_pick_many, create_branch, create_tag, delete_branch, delete_tag, list_refs,
    rename_branch, reset, revert, stash_apply, stash_drop, stash_pop, stash_push, switch_branch,
    switch_detached, switch_remote_branch, BranchRef, RefList, RemoteBranchRef, ResetMode,
    StashRef, TagRef,
};
pub use remote::{
    add_remote, delete_remote_branch, delete_remote_tag, fetch, list_remotes, pull, push, push_tag,
    push_target, push_to, remove_remote, rename_remote, set_remote_url, set_upstream, Net, Remote,
};
pub use repo::{open_repository, RepoInfo};
pub use runner::{
    git_version, run_git, run_git_cancellable, run_git_input, run_git_with, CancelToken, GitError,
    GitOutput,
};
pub use stage::{discard, stage, stage_all, unstage, unstage_all};
pub use status::{parse_status, status, BranchInfo, Change, Conflict, Status, StatusEntry};
pub use submodule::{
    add_submodule, advance_submodule, list_submodules, remove_submodule, sync_submodule,
    update_submodules, Submodule, SubmoduleCommit, SubmoduleState, MAX_SUBMODULE_COMMITS,
};
pub use tree::{list_files, read_file, reveal_target, FileContent, FileEntry, MAX_PREVIEW_BYTES};
pub use version::{parse_version, GitVersion, MIN_VERSION};
