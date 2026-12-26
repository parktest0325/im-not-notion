use super::config::cms_config::SiteEngine;
use serde::{Deserialize, Serialize};
use typeshare::typeshare;

/// 서버의 plugin.json 파싱 결과
#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PluginManifest {
    pub name: String,
    pub description: String,
    pub version: String,
    pub entry: String,
    // B55. Existing manifests predate engine selection and belong to Hugo.
    #[serde(default = "legacy_engines")]
    pub engines: Vec<SiteEngine>,
    // B57. An SSH plugin must explicitly opt in to execution on the editor PC.
    #[serde(default)]
    pub local_manual: bool,
    pub triggers: Vec<Trigger>,
}

fn legacy_engines() -> Vec<SiteEngine> {
    vec![SiteEngine::Hugo]
}

#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "type", content = "content")]
pub enum Trigger {
    #[serde(rename = "manual")]
    Manual {
        // B183. Multiple buttons may have exactly the same input fields.
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        prepare_on_pc: bool,
        label: String,
        input: Vec<InputField>,
        #[serde(default)]
        shortcut: Option<String>,
    },
    #[serde(rename = "hook")]
    Hook {
        event: HookEvent,
        #[serde(default)]
        priority: Option<u32>,
    },
    #[serde(rename = "cron")]
    Cron {
        #[serde(default)]
        id: Option<String>,
        schedule: String,
        label: String,
        #[serde(default)]
        priority: Option<u32>,
    },
}

#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[expect(clippy::enum_variant_names, reason = "AfterFile names form the shared plugin.json and generated TypeScript protocol")]
pub enum HookEvent {
    AfterFileMove,
    AfterFileSave,
    AfterFileDelete,
    AfterFileCreate,
}

#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InputField {
    pub name: String,
    #[serde(rename = "type")]
    pub field_type: String,
    #[serde(default)]
    pub engines: Option<Vec<SiteEngine>>,
    pub label: String,
    pub default: Option<String>,
    // B184. Optional, collapsible fields. Multiline passwords preserve pasted line breaks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multiline: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

/// 프론트엔드에 전달되는 플러그인 정보 (로컬+서버 병합)
#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PluginInfo {
    pub manifest: PluginManifest,
    pub local: bool,
    pub installed: bool,
    pub enabled: bool,
    pub synced: bool,
    /// B71. Present only when the compared files were all readable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_key: Option<String>,
}

/// 스크립트 stdout JSON 파싱 결과
#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PluginResult {
    pub success: bool,
    pub message: Option<String>,
    pub error: Option<String>,
    #[serde(default)]
    pub actions: Vec<PluginAction>,
    // B183. The local preparation result travels directly to the SSH job.
    #[typeshare(skip)]
    #[serde(default, skip_serializing)]
    pub prepared: Option<String>,
}

#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "type", content = "content")]
pub enum PluginAction {
    #[serde(rename = "refresh_tree")]
    RefreshTree,
    #[serde(rename = "toast")]
    Toast { message: String, toast_type: String },
    #[serde(rename = "open_file")]
    OpenFile { path: String },
    #[serde(rename = "show_result")]
    ShowResult {
        title: String,
        #[serde(default)]
        body: String,
        #[serde(default)]
        pages: Vec<ResultPage>,
    },
    #[serde(rename = "download_files")]
    DownloadFiles {
        items: Vec<DownloadItem>,
    },
}

#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResultPage {
    pub title: String,
    pub body: String,
}

#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DownloadItem {
    pub path: String,
    pub filename: String,
    pub size: String,
}

// ── NDJSON plugin protocol ──────────────────────────────────────────────

/// 플러그인 실행 중 진행률 이벤트 (`plugin:progress`).
#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PluginProgress {
    pub plugin: String,
    #[serde(default)]
    pub phase: Option<String>,
    #[serde(default)]
    pub current: Option<f64>,
    #[serde(default)]
    pub total: Option<f64>,
    #[serde(default)]
    pub message: Option<String>,
}

/// 사용자 응답이 필요한 플러그인 메시지 (`plugin:prompt`).
#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PluginPrompt {
    pub plugin: String,
    pub id: String,
    pub kind: PromptKind,
    pub title: String,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub items: Vec<PromptItem>,
    #[serde(default)]
    pub multiple: bool,
    #[serde(default)]
    pub default_value: Option<String>,
}

#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum PromptKind {
    #[serde(rename = "confirm")]
    Confirm,
    #[serde(rename = "select")]
    Select,
    #[serde(rename = "input")]
    Input,
}

#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PromptItem {
    pub value: String,
    pub label: String,
    #[serde(default)]
    pub description: Option<String>,
}
