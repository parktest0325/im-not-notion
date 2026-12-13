// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod local_preview;
mod types;
mod utils;
mod services;

use std::sync::OnceLock;
use anyhow::Result;
use tauri::Emitter;
#[cfg(target_os = "macos")]
use tauri::menu::{MenuBuilder, SubmenuBuilder};
use tauri_plugin_shell::init as shell_init;
use tauri_plugin_dialog::init as dialog_init;

static APP_HANDLE: OnceLock<tauri::AppHandle> = OnceLock::new();

pub fn emit_hook_actions(results: Vec<types::plugin::PluginResult>) {
    let Some(handle) = APP_HANDLE.get() else { return };
    for result in results {
        for action in result.actions {
            let _ = handle.emit("plugin-hook-action", &action);
        }
    }
}

/// 전역 AppHandle 접근자. 초기화되기 전 호출 시 None.
pub fn app_handle() -> Option<&'static tauri::AppHandle> {
    APP_HANDLE.get()
}
use commands::{
    workspace_command::{
        WorkspaceState, workspace_sites,
        workspace_open_server, workspace_close, workspace_list,
        workspace_search, workspace_mkdir, workspace_move_folder, workspace_remove,
        workspace_read, workspace_create, workspace_save, workspace_move, workspace_attach, workspace_image,
    },
    file_command::{
        get_file_tree, move_file_or_folder,
        new_content_for_hugo, remove_file,
        toggle_hidden_file, check_file_hidden, download_remote_files, sync_pasted_refs,
    },
    config_command::{
        load_config, save_servers, save_config, save_plugin_local_path, switch_server, check_connection,
        save_download_path, get_download_path,
    },
    ssh_command::{kill_server, start_server, check_server, execute_ssh},
    setup_command::{
        check_prerequisites_cmd, check_hugo_installed_cmd,
        detect_server_platform_cmd, get_latest_hugo_version_cmd,
        install_hugo_cmd, generate_site_name_cmd,
        create_hugo_site_cmd, validate_hugo_project_cmd,
        git_init_site_cmd, install_theme_cmd,
    },
    pty_command::{start_pty_cmd, write_pty_cmd, resize_pty_cmd, stop_pty_cmd},
    plugin_command::{
        list_plugins, install_plugin, uninstall_plugin,
        enable_plugin, disable_plugin, run_plugin,
        respond_to_plugin_prompt,
        register_plugin_cron, unregister_plugin_cron,
        list_registered_crons,
        pull_plugin, open_plugin_in_editor,
    },
    transfer_command::{
        check_upload_conflicts, check_download_conflicts,
        upload_to_remote, download_to_local,
        list_remote_dir, delete_remote_paths,
        move_remote_path, mkdir_remote_path,
        remote_home_dir,
    },
};

fn main() -> Result<()> {
    // B44. Isolate the test webview's preferences and make it easy to distinguish.
    let mut context = tauri::generate_context!();
    if local_preview::manifest_path()?.is_some() {
        let config = context.config_mut();
        config.identifier.push_str(".local");
        for window in &mut config.app.windows {
            window.title = "INN · 로컬 테스트".to_owned();
        }
    }
    tauri::Builder::default()
        .manage(std::sync::Arc::new(WorkspaceState::default()))
        .plugin(shell_init())
        .plugin(dialog_init())
        .setup(|app| {
            APP_HANDLE.set(app.handle().clone()).ok();

            // macOS: Edit 메뉴가 있어야 Cmd+C/V/X/A가 WebView에 전달됨
            #[cfg(target_os = "macos")]
            {
                let edit_menu = SubmenuBuilder::new(app, "Edit")
                    .undo()
                    .redo()
                    .separator()
                    .cut()
                    .copy()
                    .paste()
                    .select_all()
                    .build()?;
                let menu = MenuBuilder::new(app)
                    .item(&edit_menu)
                    .build()?;
                app.set_menu(menu)?;
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            workspace_sites,
            workspace_open_server,
            workspace_close,
            workspace_list,
            workspace_search,
            workspace_mkdir,
            workspace_move_folder,
            workspace_remove,
            workspace_read,
            workspace_create,
            workspace_save,
            workspace_move,
            workspace_attach,
            workspace_image,
            load_config,
            save_servers,
            save_config,
            save_plugin_local_path,
            switch_server,
            check_connection,
            get_file_tree,
            new_content_for_hugo,
            move_file_or_folder,
            remove_file,
            kill_server,
            start_server,
            check_server,
            execute_ssh,
            toggle_hidden_file,
            check_file_hidden,
            download_remote_files,
            sync_pasted_refs,
            check_prerequisites_cmd,
            check_hugo_installed_cmd,
            detect_server_platform_cmd,
            get_latest_hugo_version_cmd,
            install_hugo_cmd,
            generate_site_name_cmd,
            create_hugo_site_cmd,
            validate_hugo_project_cmd,
            git_init_site_cmd,
            install_theme_cmd,
            start_pty_cmd,
            write_pty_cmd,
            resize_pty_cmd,
            stop_pty_cmd,
            list_plugins,
            install_plugin,
            uninstall_plugin,
            enable_plugin,
            disable_plugin,
            run_plugin,
            respond_to_plugin_prompt,
            register_plugin_cron,
            unregister_plugin_cron,
            list_registered_crons,
            pull_plugin,
            open_plugin_in_editor,
            check_upload_conflicts,
            check_download_conflicts,
            upload_to_remote,
            download_to_local,
            list_remote_dir,
            delete_remote_paths,
            move_remote_path,
            mkdir_remote_path,
            remote_home_dir,
            save_download_path,
            get_download_path,
        ])
        .run(context)
        .expect("error while running tauri application");

    Ok(())
}
