use super::workspace_command::{with_tool, Response, ServerTool, Shared};
use crate::services::{
    config_service::get_hugo_config,
    ssh_service::{execute_ssh_command, get_channel_session},
};
use crate::utils::IntoInvokeError;
use tauri::ipc::InvokeError;

// B54. Do not release the active workspace between stopping and starting.
#[tauri::command]
pub async fn restart_server(state: Shared<'_>, id: String) -> Response<()> {
    with_tool(state, id, ServerTool::Restart, restart_hugo).await
}

fn restart_hugo() -> anyhow::Result<()> {
    let mut channel = get_channel_session()?;
    let hugo_config = get_hugo_config()?;
    // pkill은 프로세스가 없어도 에러를 반환하지만, 무시해도 안전함
    let _ = execute_ssh_command(
        &mut channel,
        &format!("pkill -f '{} server'", &hugo_config.hugo_cmd_path),
    );

    // Clean public/ first (wait for completion)
    let mut ch1 = get_channel_session()?;
    let _ = execute_ssh_command(
        &mut ch1,
        &format!("cd {} && rm -rf public", hugo_config.base_path),
    );

    // Fire-and-forget: exec nohup without reading output to avoid channel hang
    let mut ch2 = get_channel_session()?;
    ch2.exec(
        &format!("cd {} && nohup {} server --liveReloadPort=443 --bind=0.0.0.0 --baseURL {} --appendPort=false > ./nohup.out 2>&1 < /dev/null &", hugo_config.base_path, hugo_config.hugo_cmd_path, hugo_config.url)
    )?;
    Ok(())
}

#[tauri::command]
pub async fn check_server(state: Shared<'_>, id: String) -> Response<String> {
    with_tool(state, id, ServerTool::Restart, check_hugo).await
}

fn check_hugo() -> anyhow::Result<String> {
    let mut channel = get_channel_session()?;
    let hugo_config = get_hugo_config()?;
    // Check if hugo server process is running
    let result = execute_ssh_command(
        &mut channel,
        &format!("pgrep -f '{} server'", hugo_config.hugo_cmd_path),
    );
    match result {
        Ok(output) if !output.trim().is_empty() => Ok(output),
        _ => {
            // Process not running — read nohup.out for error details
            let mut channel2 = get_channel_session()?;
            let nohup = execute_ssh_command(
                &mut channel2,
                &format!(
                    "tail -100 {}/nohup.out 2>/dev/null || echo 'nohup.out not found'",
                    hugo_config.base_path
                ),
            )
            .unwrap_or_else(|_| "Failed to read nohup.out".to_string());
            anyhow::bail!("{nohup}")
        }
    }
}

#[tauri::command]
pub fn execute_ssh(cmd: &str) -> Result<String, InvokeError> {
    let mut channel = get_channel_session().into_invoke_err()?;
    let res = execute_ssh_command(&mut channel, cmd).into_invoke_err()?;
    Ok(res)
}
