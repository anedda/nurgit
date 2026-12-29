// No console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod appfiles;
mod commands;
mod config;
mod programs;
mod support;

use commands::{files, history, network};

fn main() {
    // Git runs this same program to ask for a password: answer and leave before any window exists.
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = nurgit_askpass::run_helper_from_env(&args) {
        std::process::exit(code);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(files::Watching::default())
        .manage(history::History::default())
        .manage(network::Network::default())
        .manage(programs::ProgramsState::default())
        .setup(|app| {
            // The programs chosen in the settings are read by Rust, from the folder of the configuration (~/.nurgit).
            if let Some(dir) = config::config_dir() {
                tauri::Manager::state::<programs::ProgramsState>(app)
                    .load(dir.join("programs.json"));
            }
            network::start_askpass(app.handle());
            // The window shows the git command that is running: every command tells it when it starts, how it goes
            // and how it ends (the arguments, with the secrets of the addresses hidden; never the environment).
            let handle = app.handle().clone();
            nurgit_git::set_observer(move |event| {
                let _ = tauri::Emitter::emit(&handle, "git-command", event);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            appfiles::config_load,
            appfiles::config_save,
            appfiles::config_backup,
            appfiles::config_path,
            programs::programs_get,
            programs::programs_set,
            commands::repository::git_version,
            commands::repository::open_difftool,
            commands::repository::git_identity,
            commands::analysis::analysis_overview,
            commands::analysis::analysis_hygiene,
            commands::analysis::analysis_health,
            commands::analysis::analysis_process,
            commands::analysis::analysis_size,
            commands::repository::repo_identity,
            commands::repository::set_repo_identity,
            commands::repository::set_git_identity,
            commands::repository::open_repository,
            commands::repository::clone_repository,
            commands::repository::init_repository,
            commands::repository::git_status,
            commands::repository::file_diff,
            commands::repository::stage_files,
            commands::repository::unstage_files,
            commands::repository::stage_all,
            commands::repository::unstage_all,
            commands::repository::discard_files,
            commands::repository::apply_rows,
            commands::repository::commit,
            commands::repository::last_commit_message,
            commands::repository::recent_commit_messages,
            commands::history::history_load,
            commands::history::history_rows,
            commands::history::history_search,
            commands::history::history_position,
            commands::history::commit_detail,
            commands::history::commit_containing,
            commands::history::commit_files,
            commands::history::commit_file,
            commands::history::compare_commits,
            commands::history::compare_file_diff,
            commands::files::show_in_file_manager,
            commands::files::open_path,
            commands::files::open_terminal,
            commands::files::open_editor,
            commands::files::ignore_add,
            commands::files::repo_files,
            commands::files::repo_file,
            commands::history::blame,
            commands::history::reflog,
            commands::history::file_history,
            commands::history::restore_file,
            commands::history::commit_file_diff,
            commands::files::watch_repository,
            commands::files::unwatch_repository,
            commands::refs::refs_list,
            commands::refs::branch_create,
            commands::refs::branch_switch,
            commands::refs::branch_switch_remote,
            commands::refs::switch_detached,
            commands::refs::branch_rename,
            commands::refs::branch_set_upstream,
            commands::refs::branch_delete,
            commands::refs::tag_create,
            commands::refs::tag_delete,
            commands::refs::stash_push,
            commands::refs::stash_apply,
            commands::refs::stash_pop,
            commands::refs::stash_drop,
            commands::refs::cherry_pick_many,
            commands::refs::cherry_pick,
            commands::refs::revert_commit,
            commands::refs::reset_to,
            commands::merge::operation_state,
            commands::merge::merge_branch,
            commands::merge::rebase_onto,
            commands::merge::rebase_plan,
            commands::merge::rebase_interactive,
            commands::merge::operation_continue,
            commands::merge::operation_abort,
            commands::merge::operation_skip,
            commands::merge::merge_message,
            commands::merge::conflict_read,
            commands::merge::conflict_resolve,
            commands::merge::conflict_resolve_whole,
            commands::submodules::submodules_list,
            commands::submodules::submodule_update,
            commands::submodules::submodule_advance,
            commands::submodules::submodule_sync,
            commands::submodules::submodule_add,
            commands::submodules::submodule_remove,
            commands::network::askpass_answer,
            commands::network::cancel_network,
            commands::network::remotes_list,
            commands::network::remote_add,
            commands::network::remote_remove,
            commands::network::remote_rename,
            commands::network::remote_set_url,
            commands::network::remote_fetch,
            commands::network::remote_pull,
            commands::network::remote_push,
            commands::network::remote_push_to,
            commands::network::remote_push_target,
            commands::network::remote_delete_branch,
            commands::network::remote_delete_tag,
            commands::network::remote_push_tag
        ])
        .run(tauri::generate_context!())
        .expect("error while running NurGit");
}
