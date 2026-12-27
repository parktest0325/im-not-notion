// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod local_preview;
mod services;
mod types;
mod utils;

use anyhow::Result;
use std::sync::OnceLock;
#[cfg(target_os = "macos")]
use tauri::menu::{MenuBuilder, SubmenuBuilder};
use tauri::Emitter;
use tauri_plugin_dialog::init as dialog_init;
use tauri_plugin_shell::init as shell_init;

static APP_HANDLE: OnceLock<tauri::AppHandle> = OnceLock::new();

pub fn emit_hook_actions(results: Vec<types::plugin::PluginResult>) {
    let Some(handle) = APP_HANDLE.get() else {
        return;
    };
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
    config_command::{
        check_connection, client_autosave_seconds, close_site_preview, get_download_path,
        inspect_explorer, inspect_site, load_config, save_config, save_download_path,
        save_plugin_local_path, save_servers, validate_explorer,
    },
    file_command::{download_remote_files, sync_pasted_refs, toggle_hidden_file},
    plugin_command::{
        disable_plugin, enable_plugin, install_plugin, list_plugins, list_registered_crons,
        open_plugin_in_editor, pull_plugin, register_plugin_cron, respond_to_plugin_prompt,
        run_plugin, uninstall_plugin, unregister_plugin_cron,
    },
    pty_command::{resize_pty_cmd, start_pty_cmd, stop_pty_cmd, write_pty_cmd},
    setup_command::{
        check_hugo_installed_cmd, check_prerequisites_cmd, create_hugo_site_cmd,
        detect_server_platform_cmd, generate_site_name_cmd, get_latest_hugo_version_cmd,
        git_init_site_cmd, install_hugo_cmd, install_theme_cmd, validate_hugo_project_cmd,
    },
    ssh_command::{
        check_server, community, notification_settings, prepare_site_visit, restart_server,
        visitor_filters, visitor_post, visitor_report,
    },
    transfer_command::{
        check_download_conflicts, check_upload_conflicts, delete_remote_paths, download_to_local,
        list_remote_dir, mkdir_remote_path, move_remote_path, remote_home_dir, upload_to_remote,
    },
    workspace_command::{
        workspace_attach, workspace_cancel_folder_stats, workspace_close, workspace_create,
        workspace_discard_images, workspace_folder, workspace_folder_stats,
        workspace_hash_post_password, workspace_image, workspace_list, workspace_move,
        workspace_open_server, workspace_read, workspace_remove, workspace_save,
        workspace_save_folder, workspace_search, workspace_sites, WorkspaceState,
    },
};

fn main() -> Result<()> {
    let mut context = tauri::generate_context!();
    // B76. The taskbar also uses the window icon, independently of the executable resource.
    #[cfg(inn_debug_icon)]
    context.set_default_window_icon(Some(tauri::include_image!("icons/debug.ico")));

    // B44. Isolate the test webview's preferences and make it easy to distinguish.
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
                let menu = MenuBuilder::new(app).item(&edit_menu).build()?;
                app.set_menu(menu)?;
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            workspace_sites,
            workspace_open_server,
            workspace_close,
            workspace_list,
            workspace_folder,
            workspace_folder_stats,
            workspace_cancel_folder_stats,
            workspace_save_folder,
            workspace_search,
            workspace_remove,
            workspace_read,
            workspace_hash_post_password,
            workspace_create,
            workspace_save,
            workspace_move,
            workspace_attach,
            workspace_discard_images,
            workspace_image,
            load_config,
            client_autosave_seconds,
            save_servers,
            save_config,
            save_plugin_local_path,
            inspect_site,
            inspect_explorer,
            validate_explorer,
            close_site_preview,
            check_connection,
            restart_server,
            visitor_report,
            visitor_filters,
            visitor_post,
            community,
            notification_settings,
            prepare_site_visit,
            check_server,
            toggle_hidden_file,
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
