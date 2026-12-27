use std::collections::HashMap;
use std::path::Path;
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use ssh2::Sftp;
use std::io::prelude::*;
use indexmap::IndexMap;

use typeshare::typeshare;
use im_not_notion::workspace::{Conflict, ExplorerGroup, PostLock, Workspace, WorkspaceDocument};

mod images;
pub use images::sync_pasted_refs;
use images::{find_image_dir, image_abs, sync_images_on_move, sync_images_on_save};

use crate::services::ssh_service::{get_sftp_session, get_channel_session, execute_ssh_command, execute_ssh_command_checked, SftpHandle};
use crate::services::config_service::get_hugo_config;
use crate::services::plugin_service;
use crate::types::config::cms_config::HugoConfig;
use crate::types::plugin::HookEvent;

// ============================================================
// 고수준 Hugo 파일 작업
// ============================================================

const FILE_TREE_MAX_DEPTH: usize = 5;

/// SFTP 세션 + Hugo 설정을 한 번에 가져옴
fn sftp_and_config() -> Result<(SftpHandle, HugoConfig)> {
    let sftp = get_sftp_session()?;
    let config = get_hugo_config()?;
    Ok((sftp, config))
}

/// content/hidden 양쪽 경로에서 작업 시도. 하나라도 성공하면 Ok, 모두 실패하면 마지막 에러 반환.
fn try_both<T, F>(items: impl IntoIterator<Item = T>, mut op: F) -> Result<()>
where
    F: FnMut(T) -> Result<()>,
{
    let mut last_err: Option<anyhow::Error> = None;
    let mut ok = false;
    for item in items {
        match op(item) {
            Ok(_) => { ok = true; }
            Err(e) => { last_err = Some(e); }
        }
    }
    if ok {
        Ok(())
    } else {
        bail!("{}", last_err.unwrap_or_else(|| anyhow::anyhow!("operation failed")))
    }
}

/// content/hidden 양쪽을 확인하여 중복되지 않는 경로를 반환.
/// 이미 존재하면 _1, _2, ... suffix를 붙인다.
fn find_unique_path(sftp: &Sftp, hugo_config: &HugoConfig, file_path: &str, index: Option<&str>) -> String {
    if let Some(index) = index {
        // B189. A new section directory owns the engine's folder file.
        let dir_part = file_path.rsplit_once('/').map_or("", |(dir, _)| dir);
        let (parent, name) = match dir_part.rfind('/') {
            Some(pos) => (&dir_part[..=pos], &dir_part[pos + 1..]),
            None => ("", dir_part),
        };

        if !path_exists(sftp, hugo_config, dir_part) {
            return file_path.to_string();
        }

        for n in 1..1000 {
            let candidate = format!("{}{}_{}", parent, name, n);
            if !path_exists(sftp, hugo_config, &candidate) {
                return format!("{candidate}/{index}");
            }
        }
        // fallback (사실상 도달 불가)
        file_path.to_string()
    } else {
        // e.g. "/parent/new_file.md" → 파일 중복 확인
        let (parent, file_name) = match file_path.rfind('/') {
            Some(pos) => (&file_path[..=pos], &file_path[pos + 1..]),
            None => ("", file_path),
        };
        let (stem, ext) = match file_name.rfind('.') {
            Some(pos) => (&file_name[..pos], &file_name[pos..]),
            None => (file_name, ""),
        };

        if !path_exists(sftp, hugo_config, file_path) {
            return file_path.to_string();
        }

        for n in 1..1000 {
            let candidate = format!("{}{}_{}{}", parent, stem, n, ext);
            if !path_exists(sftp, hugo_config, &candidate) {
                return candidate;
            }
        }
        file_path.to_string()
    }
}

/// content 경로와 hidden 경로 양쪽 모두 존재 여부 확인
fn path_exists(sftp: &Sftp, hugo_config: &HugoConfig, rel_path: &str) -> bool {
    sftp.stat(Path::new(&hugo_config.content_abs(rel_path))).is_ok()
        || sftp.stat(Path::new(&hugo_config.hidden_abs(rel_path))).is_ok()
}

// B53. Both the typed agent response and legacy find feed one tree builder.
fn section_from_paths(paths: &[(String, bool)], prefix: &str, root_name: &str, is_hidden: bool) -> FileSystemNode {
    let mut root = FileSystemNode {
        name: root_name.to_string(),
        type_: NodeType::Directory,
        is_hidden,
        is_draft: false,
        lock: None,
        children: IndexMap::new(),
    };

    for (path, directory) in paths {
        let rel = match path.strip_prefix(prefix) {
            Some(r) if r.starts_with('/') => r,
            _ => continue, // prefix 자체 또는 매칭 안 되는 줄 스킵
        };

        let parts: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
        if parts.is_empty() { continue; }

        // 경로 컴포넌트를 따라가며 트리에 삽입
        let mut current = &mut root;
        for (i, part) in parts.iter().enumerate() {
            let is_last = i == parts.len() - 1;
            let name = part.to_string();

            if is_last {
                let node_type = if *directory { NodeType::Directory } else { NodeType::File };
                current.children.entry(name.clone()).or_insert_with(|| FileSystemNode {
                    name: name.clone(),
                    type_: node_type,
                    is_hidden,
                    is_draft: false,
                    lock: None,
                    children: IndexMap::new(),
                });
            } else {
                // 중간 컴포넌트: Directory
                let entry = current.children.entry(name.clone()).or_insert_with(|| FileSystemNode {
                    name: name.clone(),
                    type_: NodeType::Directory,
                    is_hidden,
                    is_draft: false,
                    lock: None,
                    children: IndexMap::new(),
                });
                current = entry;
            }
        }
    }

    root
}

/// SSH find + grep을 하나의 명령으로 실행하여 파일 목록 + weight + date를 동시 수집.
/// 반환: (find 출력, weight map, date map)
fn fetch_files_and_weights(base_path: &str, paths: &[String]) -> (String, HashMap<String, i32>, HashMap<String, String>) {
    let mut channel = match get_channel_session() {
        Ok(ch) => ch,
        Err(_) => return (String::new(), HashMap::new(), HashMap::new()),
    };

    // find 대상 경로 조합 (경로에 공백/특수문자가 있어도 깨지지 않도록 quoting)
    let find_targets: Vec<String> = paths.iter()
        .map(|p| crate::utils::shell::quote(&format!("{}/content/{}", base_path, p)))
        .collect();
    let find_paths = find_targets.join(" ");
    let content_dir = crate::utils::shell::quote(&format!("{}/content", base_path));

    // weight/date는 front matter 블록(첫 줄의 --- 또는 +++ ~ 닫는 구분자) 안에서만
    // 추출한다 — 단순 grep은 본문의 "date: ..." 같은 줄을 오인하고, 파일당
    // 여러 번 매칭될 수 있다. nextfile로 파일당 front matter 1블록만 읽는다.
    let fm_extract = |key: &str| {
        format!(
            "find {} -name '*.md' -exec awk 'FNR==1{{fm=0}} FNR==1&&/^(---|\\+\\+\\+)/{{fm=1;next}} fm&&/^(---|\\+\\+\\+)/{{fm=0;nextfile}} fm&&/^{}[[:space:]]*[:=]/{{print FILENAME\":\"FNR\":\"$0}}' {{}} + 2>/dev/null",
            content_dir, key
        )
    };
    let cmd = format!(
        "echo '---FILES---'; find {} -maxdepth {} -printf '%y %p\\n' 2>/dev/null; echo '---WEIGHTS---'; {}; echo '---DATES---'; {}; true",
        find_paths, FILE_TREE_MAX_DEPTH, fm_extract("weight"), fm_extract("date")
    );

    let output = match execute_ssh_command(&mut channel, &cmd) {
        Ok(o) => o,
        Err(_) => return (String::new(), HashMap::new(), HashMap::new()),
    };

    // ---FILES--- / ---WEIGHTS--- / ---DATES--- 구분자로 분리
    let files_section;
    let weights_section;
    let dates_section;

    if let Some(files_start) = output.find("---FILES---") {
        let after_files = &output[files_start + "---FILES---".len()..];
        if let Some(weights_start) = after_files.find("---WEIGHTS---") {
            files_section = after_files[..weights_start].to_string();
            let after_weights = &after_files[weights_start + "---WEIGHTS---".len()..];
            if let Some(dates_start) = after_weights.find("---DATES---") {
                weights_section = after_weights[..dates_start].to_string();
                dates_section = after_weights[dates_start + "---DATES---".len()..].to_string();
            } else {
                weights_section = after_weights.to_string();
                dates_section = String::new();
            }
        } else {
            files_section = after_files.to_string();
            weights_section = String::new();
            dates_section = String::new();
        }
    } else {
        files_section = String::new();
        weights_section = String::new();
        dates_section = String::new();
    }

    // weight / date 파싱
    let prefix = format!("{}/content", base_path);
    let weights = parse_weight_output(&weights_section, &prefix);
    let dates = parse_date_output(&dates_section, &prefix);

    (files_section, weights, dates)
}

/// grep 출력에서 weight 값 파싱
fn parse_weight_output(output: &str, prefix: &str) -> HashMap<String, i32> {
    let mut map = HashMap::new();
    for line in output.lines() {
        let Some((path, rest)) = line.split_once(':') else { continue };
        let Some((_line_num, text)) = rest.split_once(':') else { continue };

        let rel = match path.strip_prefix(prefix) {
            Some(r) => r.to_string(),
            None => continue,
        };

        let trimmed = text.trim();
        let after_key = trimmed.strip_prefix("weight").unwrap_or(trimmed).trim();
        let after_sep = after_key.trim_start_matches(['=', ':']).trim();
        if let Ok(w) = after_sep.parse::<i32>() {
            map.entry(rel).or_insert(w);
        }
    }
    map
}

/// grep 출력에서 date 값 파싱
fn parse_date_output(output: &str, prefix: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in output.lines() {
        let Some((path, rest)) = line.split_once(':') else { continue };
        let Some((_line_num, text)) = rest.split_once(':') else { continue };

        let rel = match path.strip_prefix(prefix) {
            Some(r) => r.to_string(),
            None => continue,
        };

        let trimmed = text.trim();
        let after_key = trimmed.strip_prefix("date").unwrap_or(trimmed).trim();
        let after_sep = after_key.trim_start_matches(['=', ':']).trim();
        let date_str = after_sep.trim_matches('"').trim_matches('\'').trim();
        if !date_str.is_empty() {
            map.entry(rel).or_insert_with(|| date_str.to_string());
        }
    }
    map
}

/// B190. 폴더 → 글 → 폴더 파일 순으로 묶고 같은 그룹 안에서 weight → date(최신순) → name 순으로 정렬.
/// current_path: 이 노드까지의 상대 경로 (예: "/blog/post")
fn sort_tree(
    node: &mut FileSystemNode,
    current_path: &str,
    index: &str,
    weights: &HashMap<String, i32>,
    dates: &HashMap<String, String>,
    hidden_dir: &str,
    sftp_only: Option<&Workspace>,
) {
    for (name, child) in node.children.iter_mut() {
        if child.type_ == NodeType::Directory {
            sort_tree(child, &format!("{current_path}/{name}"), index, weights, dates, hidden_dir, sftp_only);
        }
    }
    if node.children.len() < 2 {
        return;
    }

    // B189. Compute each key once. Only a connection without a metadata
    // provider reads individual headers, and only for known folder pages.
    node.children.sort_by_cached_key(|name, child| {
        let folder = child.type_ == NodeType::Directory;
        let source = if folder { child.children.get(index) } else { Some(child) };
        let path = if source.is_some_and(|file| file.is_hidden) {
            format!("/{hidden_dir}{current_path}/{name}")
        } else {
            format!("{current_path}/{name}")
        };
        let (weight, date) = if let Some(site) = sftp_only.filter(|_| folder && source.is_some()) {
            site.page_folder_order(path.trim_start_matches('/'))
        } else {
            let key = if folder { format!("{path}/{index}") } else { path };
            (weights.get(&key).copied(), dates.get(&key).cloned())
        };
        (
            ExplorerGroup::of(folder, name, Some(index)),
            weight.unwrap_or(i32::MAX),
            std::cmp::Reverse(date),
            name.clone(),
        )
    });
}

// CMS-05. Some accounts expose only SFTP. Preserve sections and hidden paths even without
// the optional shell command used to collect weights and dates in one round trip.
fn sftp_section(sftp: &Sftp, path: &str, name: &str, hidden: bool, depth: usize) -> Result<FileSystemNode> {
    let mut tree = FileSystemNode {
        name: name.to_owned(), type_: NodeType::Directory, is_hidden: hidden, is_draft: false, lock: None, children: IndexMap::new(),
    };
    if depth == 0 { return Ok(tree); }
    let entries = match sftp.readdir(Path::new(path)) {
        Ok(entries) => entries,
        Err(error) if matches!(error.code(), ssh2::ErrorCode::SFTP(2 | 10)) => return Ok(tree),
        Err(error) => return Err(error.into()),
    };
    for (child, stat) in entries {
        let Some(name) = child.file_name().and_then(|s| s.to_str()) else { continue };
        if name.starts_with('.') { continue; }
        let entry = if stat.is_dir() {
            sftp_section(sftp, &format!("{path}/{name}"), name, hidden, depth - 1)?
        } else if stat.is_file() && name.ends_with(".md") {
            FileSystemNode {
                name: name.into(), type_: NodeType::File, is_hidden: hidden, is_draft: false, lock: None, children: IndexMap::new(),
            }
        } else { continue };
        tree.children.insert(name.into(), entry);
    }
    Ok(tree)
}

// B53. Query registered sections once. Only a site without an agent uses find/awk.
pub fn build_file_tree(workspace: &Workspace, index: &str) -> Result<Vec<FileSystemNode>> {
    anyhow::ensure!(workspace.uses_sections(), "섹션 목록을 지원하지 않는 연결입니다.");
    let hugo_config = get_hugo_config()?;
    let mut all_paths = hugo_config.content_paths.clone();
    if !hugo_config.hidden_path.is_empty() {
        for section in &hugo_config.content_paths {
            all_paths.push(format!("{}/{}", hugo_config.hidden_path.trim_matches('/'), section));
        }
    }
    let content_prefix = hugo_config.content_abs("");
    let mut paths = Vec::new();
    let (weights, dates, fallback) = if let Some(entries) = workspace.hugo_sections(&all_paths, FILE_TREE_MAX_DEPTH as u8)? {
        let mut weights = HashMap::new();
        let mut dates = HashMap::new();
        for entry in entries {
            let key = format!("/{}", entry.path);
            if let Some(weight) = entry.weight { weights.insert(key.clone(), weight); }
            if let Some(date) = entry.date { dates.insert(key.clone(), date); }
            paths.push((format!("{content_prefix}{key}"), entry.directory));
        }
        (weights, dates, None)
    } else {
        let (output, weights, dates) = fetch_files_and_weights(&hugo_config.base_path, &all_paths);
        let fallback = output.trim().is_empty().then(get_sftp_session).transpose()?;
        for line in output.lines() {
            if let Some((kind @ ("d" | "f"), path)) = line.split_once(' ') {
                paths.push((path.to_owned(), kind == "d"));
            }
        }
        (weights, dates, fallback)
    };
    let section_tree = |path: &str, section: &str, hidden: bool| match &fallback {
        Some(sftp) => sftp_section(sftp, path, section, hidden, FILE_TREE_MAX_DEPTH),
        None => Ok(section_from_paths(&paths, path, section, hidden)),
    };

    let mut sections = Vec::new();

    for section in &hugo_config.content_paths {
        // 섹션 트리 파싱
        let section_abs = format!("{}/{}", content_prefix, section);
        let mut tree = section_tree(&section_abs, section, false)?;

        // hidden 트리 파싱 + 병합
        if !hugo_config.hidden_path.is_empty() {
            let hidden_abs = format!("{}/{}/{}", content_prefix, hugo_config.hidden_path.trim_matches('/'), section);
            let hidden_tree = section_tree(&hidden_abs, section, true)?;
            if !hidden_tree.children.is_empty() {
                merge_tree(&mut tree, hidden_tree);
            }
        }

        // B190. Hidden-only folders and merged posts belong in the same groups.
        sort_tree(
            &mut tree,
            &format!("/{section}"),
            index,
            &weights,
            &dates,
            hugo_config.hidden_path.trim_matches('/'),
            fallback.as_ref().map(|_| workspace),
        );
        sections.push(tree);
    }

    Ok(sections)
}

// B55. Only reload a post if a post-save action could have changed it.
pub enum PostSave { Unchanged, Reload, Incomplete }

/// B54. Image synchronization and hooks can be enabled independently.
pub fn after_manual_save(workspace: &Workspace, document: &WorkspaceDocument) -> Result<PostSave> {
    if workspace.info.capabilities.sync_images {
        let (sftp, hugo_config) = sftp_and_config()?;
        // CMS-07. Do not overwrite edits made while copying external images.
        if let Err(e) = sync_images_on_save(&sftp, &hugo_config, workspace, document) {
            if e.is::<Conflict>() { return Err(e); }
            crate::emit_hook_actions(vec![crate::types::plugin::PluginResult {
                prepared: None,
                success: false,
                message: Some(format!("Image sync failed: {}", e)),
                error: None,
                actions: vec![crate::types::plugin::PluginAction::Toast {
                    message: format!("Image sync failed: {}", e),
                    toast_type: "warning".to_string(),
                }],
            }]);
            return Ok(PostSave::Incomplete);
        }
    }
    let ran = plugin_service::after_event(workspace, HookEvent::AfterFileSave,
        serde_json::json!({ "path": format!("/{}", document.path) }));
    Ok(if ran || workspace.info.capabilities.sync_images { PostSave::Reload } else { PostSave::Unchanged })
}

/// Hugo 새 콘텐츠 생성 (중복 이름 자동 처리)
pub fn create_content(file_path: &str, index: Option<&str>) -> Result<String> {
    let (sftp, hugo_config) = sftp_and_config()?;
    let mut channel = get_channel_session()?;

    let unique_path = find_unique_path(&sftp, &hugo_config, file_path, index);

    // unique_path에 섹션이 포함됨: e.g. "/posts/my-post/_index.md"
    let clean_path = unique_path.trim_start_matches('/');
    // clean_path(사용자 입력 유래)와 base_path는 quoting 필수.
    // hugo_cmd_path는 `~` 확장이 필요할 수 있어 quoting하지 않는다 (설정값).
    execute_ssh_command_checked(
        &mut channel,
        &format!(
            "cd {} ; {} new {}",
            crate::utils::shell::quote(&hugo_config.base_path),
            hugo_config.hugo_cmd_path,
            crate::utils::shell::quote(clean_path),
        ),
    )?;


    Ok(unique_path)
}

/// 파일/폴더 삭제 (content + hidden 양쪽 시도)
/// 이미지 디렉토리는 삭제하지 않음 (고아로 유지, 플러그인에서 정리)
pub fn remove_content(path: &str) -> Result<()> {
    let (mut sftp, hugo_config) = sftp_and_config()?;
    let targets = [hugo_config.content_abs(path), hugo_config.hidden_abs(path)];
    try_both(targets, |p| rmrf_file(&mut sftp, Path::new(&p)))?;


    Ok(())
}

// CMS-08, B43. A missing path is expected when one tree has no copy of a post.
fn exists(sftp: &Sftp, path: &str) -> Result<bool> {
    match sftp.stat(Path::new(path)) {
        Ok(_) => Ok(true),
        Err(e) if matches!(e.code(), ssh2::ErrorCode::SFTP(2 | 10)) => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub fn move_content(workspace: &Workspace, src: &str, dst: &str) -> Result<()> {
    anyhow::ensure!(workspace.uses_sections(), "등록된 Hugo 연결이 필요합니다.");
    let (sftp, config) = sftp_and_config()?;
    let mut candidates = vec![(config.content_abs(src), config.content_abs(dst))];
    if !config.hidden_path.trim_matches('/').is_empty() {
        candidates.push((config.hidden_abs(src), config.hidden_abs(dst)));
    }

    // Check all destinations before the first rename, including the old sectionless layout.
    let mut moves = Vec::new();
    for (from, to) in candidates {
        if exists(&sftp, &to)? {
            bail!("Destination already exists: {}", dst);
        }
        if exists(&sftp, &from)? {
            moves.push((from, to));
        }
    }
    if moves.is_empty() {
        bail!("Source does not exist: {}", src);
    }
    if let Some(from) = find_image_dir(&sftp, &config, src)? {
        let to = image_abs(&config, dst);
        if exists(&sftp, &to)? {
            bail!("이미지 폴더가 이미 존재합니다. {}", dst);
        }
        moves.push((from, to));
    }

    let mut completed = 0;
    let moved = (|| {
        for (from, to) in &moves {
            move_file(&sftp, Path::new(from), Path::new(to))?;
            completed += 1;
        }
        sync_images_on_move(workspace, &sftp, &config, src, dst)
    })();
    if let Err(error) = moved {
        let mut failed = vec![];
        for (from, to) in moves[..completed].iter().rev() {
            if move_file(&sftp, Path::new(to), Path::new(from)).is_err() {
                failed.push(from.as_str());
            }
        }
        if !failed.is_empty() {
            return Err(error.context(format!("원래 경로 복구 실패: {}", failed.join(", "))));
        }
        return Err(error);
    }
    drop(sftp);


    Ok(())
}

// ============================================================
// 저수준 SFTP 작업
// ============================================================

fn serialize_values<S>(
    map: &IndexMap<String, FileSystemNode>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let vec: Vec<&FileSystemNode> = map.values().collect();
    vec.serialize(serializer)
}

// children 을 IndexMap 으로 가진 구조체
#[typeshare]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileSystemNode {
    pub name:       String,
    pub type_:      NodeType,
    pub is_hidden:  bool,
    #[serde(default)]
    pub is_draft: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock: Option<PostLock>,
    #[typeshare(serialized_as = "Vec<FileSystemNode>")]
    #[serde(serialize_with = "serialize_values")]
    pub children:   IndexMap<String, FileSystemNode>,
}

#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum NodeType {
    File,
    Directory,
}


// public_list(root) 에 hidden_list 를 병합한다.
// public 쪽의 FileSystemNode 에 추가하는 것
// hidden_list 는 이미 is_hidden=true 로 세팅되어 있다고 가정.
pub fn merge_tree(
    public_list: &mut FileSystemNode,
    hidden_list: FileSystemNode,
) {
    // ex) name: "test_outerdir", 
    //     hidden_child: ["test_innerdir", "test.md" ...]
    for (name, hidden_child) in hidden_list.children {
        match hidden_child.type_ {
            // hidden_child가 디렉터리인 경우
            NodeType::Directory => {
                // 만약 디렉터리가 없는 경우
                let entry = public_list
                    .children
                    .entry(name.clone())
                    // or_insert_with 를 사용하면 key가 없을때만 생성
                    .or_insert_with(||FileSystemNode {    
                        name,
                        type_: NodeType::Directory,
                        is_draft: false,
                        lock: None,
                        is_hidden: false,            // public에 없는 폴더라면 메인 우선이라 false 기본값
                        children: IndexMap::new(),
                    });
                // 하위 디렉터리 재귀 병합    
                merge_tree(entry, hidden_child);
            }
            // 파일인 경우
            NodeType::File => {
                // 파일 이름 중복 시 메인 우선, 없으면 숨김 파일 추가
                public_list.children.entry(name).or_insert(hidden_child);
            }
        }
    }
}


// 재귀적으로 폴더 생성
pub fn mkdir_recursive(sftp: &Sftp, path: &Path) -> Result<()> {
    // 원격(Linux) 경로는 항상 '/'로 조립한다 — Windows에서 PathBuf로 합치면
    // '\' 구분자가 들어가 원격에 백슬래시가 포함된 잘못된 이름이 생긴다
    let path_str = path.to_string_lossy();
    let mut current = String::new();
    for comp in path_str.split('/').filter(|c| !c.is_empty()) {
        current.push('/');
        current.push_str(comp);
        if sftp.stat(Path::new(&current)).is_err() {
            sftp.mkdir(Path::new(&current), 0o755)?;
        }
    }
    Ok(())
}


// 폴더를 만든 후 그 위치로 파일(폴더) 이동
pub fn move_file(sftp: &Sftp, src: &Path, dst: &Path) -> Result<()> {
    // CMS-08. A rename within one directory already proves that the parent exists.
    if let Some(parent) = dst.parent().filter(|parent| Some(*parent) != src.parent()) {
        match sftp.stat(parent) {
            Ok(_) => {},
            Err(_) => {
                mkdir_recursive(sftp, parent)?;
            }
        }
    }
    sftp.rename(src, dst, Some(ssh2::RenameFlags::empty()))?;
    Ok(())
}


// 재귀적으로 모든 하위 파일(폴더) 삭제
pub fn rmrf_file(sftp: &mut ssh2::Sftp, remote: &Path) -> Result<()> {
    // B55. Removing a plugin directory must never traverse a linked directory.
    let meta = sftp.lstat(remote)?;
    if meta.is_dir() {
        // 재귀
        for entry in sftp.readdir(remote)? {
            let (child, _) = entry;
            rmrf_file(sftp, &child)?;          // child 는 PathBuf
        }
        sftp.rmdir(remote)?;
    } else {
        sftp.unlink(remote)?;
    }
    Ok(())
}


pub fn get_file(sftp: &Sftp, path: &Path) -> Result<String> {
    let mut file = sftp.open(path)?;
    let mut content = String::new();
    file.read_to_string(&mut content)?;
    Ok(content)
}


/// 여러 원격 파일을 한 SFTP 세션으로 일괄 다운로드.
/// 각 파일의 성공/실패를 개별 반환.
pub fn download_remote_batch(items: Vec<(String, String)>) -> Vec<Result<(), String>> {
    let sftp = match get_sftp_session() {
        Ok(s) => s,
        Err(e) => return items.iter().map(|_| Err(e.to_string())).collect(),
    };
    items
        .into_iter()
        .map(|(remote, local)| {
            let mut remote_file = sftp
                .open(Path::new(&remote))
                .map_err(|e| format!("{}: {}", remote, e))?;
            let mut data = Vec::new();
            remote_file
                .read_to_end(&mut data)
                .map_err(|e| format!("{}: {}", remote, e))?;
            std::fs::write(&local, &data)
                .map_err(|e| format!("{}: {}", local, e))?;
            Ok(())
        })
        .collect()
}
