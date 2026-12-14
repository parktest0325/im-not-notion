//! B55. Cron is optional. Only installed manifests supply schedules and entry points.
use super::{installed, site::valid_id, validate_plugin_name, PluginManifest, PluginSite, Trigger};
use crate::services::ssh_service::{execute_ssh_command_checked, get_channel_session};
use crate::utils::shell::quote;
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::io::{Read, Write};

pub fn cron_available() -> bool {
    let Ok(mut channel) = get_channel_session() else {
        return false;
    };
    execute_ssh_command_checked(&mut channel,
        "command -v crontab >/dev/null && command -v flock >/dev/null && python3 -c 'import fcntl, sys; sys.exit(sys.version_info < (3, 8))'")
        .is_ok()
}

pub struct CronScheduler<'a>(pub &'a PluginSite);

impl CronScheduler<'_> {
    // A single remote update holds a per-account lock across read, edit and write.
    // A failed read never turns into an empty replacement crontab.
    fn request(&self, mut data: Value) -> Result<Vec<String>> {
        ensure!(self.0.cron, "이 서버에서 예약 실행을 지원하지 않습니다.");
        data["context"] = json!(self.0.context);
        let mut channel = get_channel_session()?;
        channel.exec(&format!(
            "python3 -c {}",
            quote(include_str!("scheduler.py"))
        ))?;
        channel.write_all(&serde_json::to_vec(&data)?)?;
        channel.send_eof()?;
        let mut result = String::new();
        channel.read_to_string(&mut result)?;
        let mut detail = String::new();
        channel.stderr().read_to_string(&mut detail)?;
        channel.wait_close()?;
        ensure!(
            channel.exit_status()? == 0,
            "예약 작업 오류. {}",
            detail.trim()
        );
        serde_json::from_str(&result).context("예약 작업 목록을 읽지 못했습니다.")
    }

    pub fn list(&self) -> Result<Vec<String>> {
        self.request(json!({"action": "list"}))
    }

    pub fn toggle(&self, name: &str, id: &str, enable: bool) -> Result<()> {
        ensure!(valid_id(id), "예약 ID를 확인하세요.");
        let manifest = installed(self.0, name, enable)?;
        let (schedule, label) = manifest
            .triggers
            .iter()
            .find_map(|trigger| match trigger {
                Trigger::Cron {
                    id: Some(key),
                    schedule,
                    label,
                    ..
                } if key == id => Some((schedule, label)),
                _ => None,
            })
            .context("설치된 플러그인에서 예약을 찾지 못했습니다.")?;
        let mut data = json!({
            "action": if enable { "enable" } else { "disable" },
            "name": name, "id": id, "label": label,
        });
        if enable {
            data["schedule"] = json!(schedule);
            data["entry"] = json!(manifest.entry);
            data["runner"] = json!(include_str!("run_job.py"));
        }
        self.request(data)?;
        Ok(())
    }

    // A server may lose cron support after a job has been registered. Never silently
    // revive such jobs on re-enable, or orphan them on uninstall.
    fn ensure_no_saved_jobs(&self, name: &str) -> Result<()> {
        validate_plugin_name(name)?;
        let mut channel = get_channel_session()?;
        let command = format!(
            "for f in \"$HOME/.inn_plugins/jobs.d/{}/{name}/\"*.json; do test ! -e \"$f\" || exit 1; done",
            self.0.context.site_id
        );
        execute_ssh_command_checked(&mut channel, &command).context(
            "기존 예약을 확인할 수 없습니다. 서버의 예약 도구를 복구한 뒤 다시 시도하세요.",
        )?;
        Ok(())
    }

    pub fn check_replacement(&self, previous: &PluginManifest, new: &PluginManifest) -> Result<()> {
        let changed = changed_jobs(previous, new);
        if changed.is_empty() {
            return Ok(());
        }
        if !self.0.cron {
            return self.ensure_no_saved_jobs(&previous.name);
        }
        let active = self.list()?;
        ensure!(
            !changed.iter().any(|key| active.contains(key)),
            "등록된 예약의 시간이나 실행 파일이 바뀝니다. 해당 예약을 해제한 뒤 업데이트하세요."
        );
        Ok(())
    }

    pub fn remove_all(&self, manifest: &PluginManifest) -> Result<()> {
        let name = &manifest.name;
        validate_plugin_name(name)?;
        if !manifest
            .triggers
            .iter()
            .any(|t| matches!(t, Trigger::Cron { .. }))
        {
            return Ok(());
        }
        if !self.0.cron {
            return self.ensure_no_saved_jobs(name);
        }
        self.request(json!({"action":"remove", "name":name}))?;
        Ok(())
    }
}

// Display names can change without affecting a job with an explicit stable ID.
fn changed_jobs(previous: &PluginManifest, new: &PluginManifest) -> Vec<String> {
    let mut keys = Vec::new();
    for trigger in &previous.triggers {
        let Trigger::Cron {
            id: Some(id),
            label,
            schedule,
            ..
        } = trigger
        else {
            continue;
        };
        let matching = new.triggers.iter().find_map(|candidate| match candidate {
            Trigger::Cron {
                id: Some(key),
                label,
                schedule: expr,
                ..
            } if id == key && schedule == expr && previous.entry == new.entry => Some(label),
            _ => None,
        });
        if matching.is_none() {
            keys.push(format!("{}:{id}", previous.name));
        }
        if matching != Some(label) {
            keys.push(format!("legacy:{}:{label}", previous.name));
        }
    }
    keys
}

#[test]
fn b55_change_schedule_only_after_disabling_affected_job() -> Result<()> {
    let parse = |label, schedule| {
        super::site::parse_manifest("saved", &json!({
            "name":"saved", "description":"sample", "entry":"main.py", "version":"1",
            "triggers":[{"type":"cron","content":{"id":"daily","label":label,"schedule":schedule}}]
        }).to_string())
    };
    let original = parse("backup", "@daily")?;
    let mut next = parse("Back up now", "@daily")?;
    assert!(changed_jobs(&original, &original).is_empty());
    assert_eq!(changed_jobs(&original, &next), ["legacy:saved:backup"]);
    let expected = ["saved:daily", "legacy:saved:backup"];
    assert_eq!(
        changed_jobs(&original, &parse("backup", "@weekly")?),
        expected
    );
    next.entry = "new.py".into();
    assert_eq!(changed_jobs(&original, &next), expected);
    next.triggers.clear();
    assert_eq!(changed_jobs(&original, &next), expected);
    Ok(())
}
