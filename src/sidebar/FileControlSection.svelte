<script lang="ts">
    // B46/B47. All connections share this search, tag filter, tree and context menu.
    import { session } from "../workspace/session";
    import { childPath, parentPath, filterTree, pathsWithParents, type SearchMatch } from "../workspace/contentTree";
    import { describe } from "../workspace/api";
    import PathDialog from "../workspace/PathDialog.svelte";
    import { Search, RefreshCw, FilePlus, FolderPlus, FolderInput, ChevronsUpDown, ChevronsDownUp } from "lucide-svelte";
    import { addToast, treeContextMenu, closeTabsUnder, renamingPath, selectedCursor, relativeFilePath, gotoLine } from "../stores";
    import ConfirmModal from "./ConfirmModal.svelte";
    import TreeNode from "./TreeNode.svelte";
    import { onMount, afterUpdate, onDestroy } from "svelte";
    import { dropTargetPath, registerMoveHandler, HOVER_EXPAND_MS } from "./treeDrag";

    const { tree, site, current, busy } = session();
    const { directoryStructure, refreshList, canChange, loading, changes } = tree;
    const rootName = site.content_dir || "Markdown";
    let dialog: PathDialog;
    let searchSeq = 0;
    let tagsSeq = 0;
    let lastChange = 0;

    interface GroupedResult {
        file_path: string;
        is_hidden: boolean;
        matches: { line_num: number; line_text: string }[];
    }

    let searchTerm: string = "";
    let activeSection: string | null = null;
    let initialized = false;

    let searchResults: GroupedResult[] = [];
    let isSearching = false;
    let hasSearched = false;
    let activeResultKey = "";

    onMount(() => { refreshList(); });

    // 최초 로드 시에만 첫 번째 섹션 활성화
    $: {
        if ($directoryStructure.length > 0 && !initialized) {
            activeSection = $directoryStructure[0].name;
            initialized = true;
        }
    }

    function setSectionExpanded(event: MouseEvent, sectionName: string, expand: boolean) {
        event.stopPropagation();
        if (expand) activeSection = sectionName;
        tree.expandAll("/" + sectionName, expand);
    }

    function toggleSection(name: string) {
        if (activeSection === name) {
            activeSection = null;
        } else {
            activeSection = name;
        }
    }

    // 드래그 중 닫힌 섹션 헤더 위에 잠시 머물면 자동으로 열기
    let sectionHoverTimer: ReturnType<typeof setTimeout> | null = null;
    let sectionHoverName: string | null = null;
    $: {
        const target = $dropTargetPath;
        const hovered = target
            ? $directoryStructure.find(s => `/${s.name}` === target)?.name ?? null
            : null;
        if (hovered != null && hovered !== activeSection) {
            if (sectionHoverName !== hovered) {
                if (sectionHoverTimer) clearTimeout(sectionHoverTimer);
                sectionHoverName = hovered;
                sectionHoverTimer = setTimeout(() => {
                    activeSection = sectionHoverName;
                    sectionHoverTimer = null;
                    sectionHoverName = null;
                }, HOVER_EXPAND_MS);
            }
        } else {
            if (sectionHoverTimer) {
                clearTimeout(sectionHoverTimer);
                sectionHoverTimer = null;
            }
            sectionHoverName = null;
        }
    }

    onDestroy(() => {
        searchSeq++;
        tagsSeq++;
        releaseMoveHandler();
        if (sectionHoverTimer) clearTimeout(sectionHoverTimer);
    });

    let pendingDelete: { path: string; directory: boolean } | null = null;
    async function createInSection(sectionName: string, createType: "File" | "Directory") {
        activeSection = sectionName;
        await create("/" + sectionName, createType);
    }

    async function menuCreate(createType: "File" | "Directory") {
        const menu = $treeContextMenu;
        treeContextMenu.set(null);
        if (!menu) return;
        if (menu.isSection) activeSection = menu.path.slice(1);
        await create(menu.path, createType);
    }

    async function create(dir: string, createType: "File" | "Directory") {
        if (!canChange()) return;
        if (!site.hugo_tools) {
            await dialog.promptPath(createType === "Directory" ? "directory" : "file", dir);
            return;
        }
        try {
            const file = createType === "Directory" ? "new_folder/_index.md" : "new_file.md";
            const createdPath = await tree.createHugo(childPath(dir, file));
            tree.reveal(createdPath);
            selectedCursor.set(createdPath);
            relativeFilePath.set(createdPath);
            await refreshList();
            addToast("만들었습니다.", "success");
        } catch (error) { addToast(describe(error)); }
    }

    function onSectionContextMenu(event: MouseEvent, sectionName: string) {
        event.preventDefault();
        event.stopPropagation();
        treeContextMenu.set({
            x: event.clientX,
            y: event.clientY,
            path: `/${sectionName}`,
            isDir: true,
            isSection: true,
        });
    }

    function menuRename() {
        const menu = $treeContextMenu;
        treeContextMenu.set(null);
        if (menu) renamingPath.set(menu.path);
    }

    function menuMove() {
        const menu = $treeContextMenu;
        treeContextMenu.set(null);
        if (menu) dialog.promptPath("move", menu.path, menu.isDir);
    }

    function menuDelete() {
        const menu = $treeContextMenu;
        treeContextMenu.set(null);
        if (menu && canChange()) pendingDelete = { path: menu.path, directory: menu.isDir };
    }

    async function confirmDelete() {
        if (!pendingDelete || !canChange()) return;
        const { path, directory } = pendingDelete;
        pendingDelete = null;
        try {
            await tree.remove(path, directory);
            closeTabsUnder(path);
            if ($relativeFilePath === path || $relativeFilePath.startsWith(path + "/")) relativeFilePath.set("");
            if ($selectedCursor === path || $selectedCursor.startsWith(path + "/")) selectedCursor.set("");
            await refreshList();
            addToast("삭제했습니다.", "success");
        } catch (error) { addToast(describe(error)); }
    }

    const releaseMoveHandler = registerMoveHandler(async (src: string, dstDir: string) => {
        if (parentPath(src) === dstDir || !canChange()) return;
        try {
            const name = src.slice(src.lastIndexOf("/") + 1);
            await tree.move(src, childPath(dstDir, name));
            activeSection = site.hugo_tools ? dstDir.split("/")[1] : "";
            addToast("이동했습니다.", "success");
        } catch (error) { addToast(describe(error)); }
    });

    function groupByFile(matches: SearchMatch[]): GroupedResult[] {
        const map = new Map<string, { is_hidden: boolean; items: { line_num: number; line_text: string }[] }>();
        for (const m of matches) {
            let entry = map.get(m.file_path);
            if (!entry) {
                entry = { is_hidden: m.is_hidden, items: [] };
                map.set(m.file_path, entry);
            }
            entry.items.push({ line_num: m.line_num, line_text: m.line_text });
        }
        return Array.from(map.entries()).map(([file_path, { is_hidden, items }]) => ({ file_path, is_hidden, matches: items }));
    }

    async function doSearch() {
        const query = searchTerm.trim();
        if (!query) { clearSearch(); return; }
        const seq = ++searchSeq;
        isSearching = true;
        hasSearched = true;
        searchResults = [];
        activeResultKey = "";
        try {
            const raw = await tree.search(query, searchTags, tagMatchAll);
            if (seq === searchSeq) searchResults = groupByFile(raw);
        } catch (error) {
            if (seq === searchSeq) addToast(describe(error));
        } finally {
            if (seq === searchSeq) isSearching = false;
        }
    }

    function clearSearch() {
        searchSeq++;
        searchTerm = "";
        searchResults = [];
        isSearching = false;
        hasSearched = false;
        if ($relativeFilePath) {
            tree.reveal($relativeFilePath);
            if (!site.hugo_tools) refreshList(false);
        }
    }

    // ── 태그 필터 (검색 결과 화면이 아니라 섹션 트리 자체를 필터링) ──
    let tagInput = "";
    let searchTags: string[] = [];
    let tagMatchAll = false; // 기본 OR
    let showTagPopover = false;
    let chipsEl: HTMLDivElement | null = null;
    let hiddenTagCount = 0;
    let tagFilterPaths: Set<string> | null = null;

    async function refreshTagFilter() {
        const seq = ++tagsSeq;
        if (searchTags.length === 0) {
            tagFilterPaths = null;
            return;
        }
        try {
            const raw = await tree.search("", searchTags, tagMatchAll);
            if (seq === tagsSeq) tagFilterPaths = pathsWithParents(raw);
        } catch (error) {
            if (seq === tagsSeq) { tagFilterPaths = null; addToast(describe(error)); }
        }
    }

    $: if ($changes !== lastChange) {
        lastChange = $changes;
        onTagsChanged();
    }

    $: displayStructure = tagFilterPaths
        ? $directoryStructure.map((s) => ({
              ...s,
              children: filterTree(s.children, `/${s.name}`, tagFilterPaths!),
          }))
        : $directoryStructure;

    function onTagsChanged() {
        refreshTagFilter();
        // 텍스트 검색 결과가 떠 있으면 태그 제한을 반영해 갱신
        if (searchTerm.trim() && hasSearched) doSearch();
    }

    function addTag() {
        const t = tagInput.trim();
        tagInput = "";
        if (!t || searchTags.includes(t)) return;
        searchTags = [...searchTags, t];
        onTagsChanged();
    }

    function removeTag(tag: string) {
        searchTags = searchTags.filter((x) => x !== tag);
        if (searchTags.length === 0) showTagPopover = false;
        onTagsChanged();
    }

    function clearTags() {
        searchTags = [];
        showTagPopover = false;
        onTagsChanged();
    }

    /** 태그 문자열 해시 → hue (같은 태그는 항상 같은 색) */
    function tagHue(tag: string): number {
        let h = 0;
        for (let i = 0; i < tag.length; i++) {
            h = (h * 31 + tag.charCodeAt(i)) >>> 0;
        }
        return h % 360;
    }

    // 한 줄에 다 안 들어가는 칩 개수 측정 → [+n] 배지 표시용
    afterUpdate(() => {
        if (!chipsEl) {
            if (hiddenTagCount !== 0) hiddenTagCount = 0;
            return;
        }
        const limit = chipsEl.clientWidth; // padding-right가 배지 공간 확보
        let fit = 0;
        for (const el of Array.from(chipsEl.querySelectorAll<HTMLElement>(".tag-chip"))) {
            if (el.offsetLeft + el.offsetWidth <= limit) fit++;
        }
        const hidden = searchTags.length - fit;
        if (hidden !== hiddenTagCount) hiddenTagCount = hidden;
    });

    // 캡처 단계에서 처리 — 트리 항목들의 stopPropagation에 막히지 않고
    // 어디를 클릭하든 메뉴가 닫힌다 (메뉴 내부 클릭만 예외)
    function onWindowClick(e: MouseEvent) {
        const t = e.target as HTMLElement;
        if (!t?.closest?.(".tag-popover, .tag-more")) showTagPopover = false;
        if (!t?.closest?.(".tree-context-menu")) treeContextMenu.set(null);
    }

    function onWindowContextMenu() {
        treeContextMenu.set(null);
    }

    function onSearchKeydown(e: KeyboardEvent) {
        if (e.isComposing) return;
        if (e.key === "Enter") {
            doSearch();
        } else if (e.key === "Escape") {
            clearSearch();
        }
    }

    function openSearchResult(filePath: string, lineNum: number) {
        if ($busy) return;
        activeResultKey = `${filePath}:${lineNum}`;
        selectedCursor.set(filePath);
        relativeFilePath.set(filePath);
        gotoLine.set(lineNum);
    }

    /** Extract display name from file path: "/blog/my-post/_index.md" → "my-post" */
    function displayName(filePath: string): string {
        const parts = filePath.split('/').filter(Boolean);
        // If ends with _index.md, use parent folder name
        if (parts.length >= 2 && parts[parts.length - 1] === '_index.md') {
            return parts[parts.length - 2];
        }
        // Otherwise use filename without extension
        const last = parts[parts.length - 1] || filePath;
        return last.replace(/\.md$/, '');
    }
</script>

<svelte:window on:click|capture={onWindowClick} on:contextmenu={onWindowContextMenu} />

<div class="flex flex-col h-full" style="font-family: var(--font-mono); font-size: 13px;">
    <!-- 검색 영역 -->
    <div class="flex space-x-2 h-8 mb-2" style="flex-wrap: nowrap;">
        <input
            type="text"
            aria-label="본문 검색" placeholder="본문 검색"
            class="flex-grow p-2 border rounded text-sm"
            bind:value={searchTerm}
            on:keydown={onSearchKeydown}
            style="min-width: 0; width: auto; flex-grow: 1;"
        />
        <button on:click={doSearch} title="검색" aria-label="검색">
            <div class="w-5 h-5">
                <Search size="100%" />
            </div>
        </button>
        <button on:click={() => refreshList()} title="목록 새로고침" aria-label="목록 새로고침">
            <div class="w-5 h-5">
                <RefreshCw size="100%" />
            </div>
        </button>
    </div>

    <!-- 태그 필터: Enter로 추가, 칩 클릭으로 제거, [+n] 클릭 시 전체 목록 말풍선 -->
    <div class="flex space-x-2 h-8 mb-2" style="flex-wrap: nowrap;">
        <input
            type="text"
            aria-label="태그 필터" placeholder="태그 입력 후 Enter"
            class="flex-grow p-2 border rounded text-sm"
            bind:value={tagInput}
            on:keydown={(e) => { if (!e.isComposing && e.key === "Enter") addTag(); }}
            style="min-width: 0; width: auto; flex-grow: 1;"
        />
        <button
            class="tag-mode-btn"
            title={tagMatchAll ? "모든 태그 포함(AND) — 클릭 시 OR" : "하나라도 포함(OR) — 클릭 시 AND"}
            on:click={() => { tagMatchAll = !tagMatchAll; if (searchTags.length > 0) onTagsChanged(); }}
        >
            {tagMatchAll ? "AND" : "OR"}
        </button>
        <button
            class="tag-mode-btn tag-clear-btn"
            title="태그 모두 지우기" aria-label="태그 모두 지우기"
            disabled={searchTags.length === 0}
            on:click={clearTags}
        >×</button>
    </div>
    {#if searchTags.length > 0}
        <div class="tag-chips-wrap">
            <div class="tag-chips" bind:this={chipsEl}>
                {#each searchTags as tag (tag)}
                    <button class="tag-chip" style="--tag-h: {tagHue(tag)}" title="태그 제거" on:click={() => removeTag(tag)}>{tag} ×</button>
                {/each}
            </div>
            {#if hiddenTagCount > 0}
                <button class="tag-more" title="모든 태그 보기" on:click={() => (showTagPopover = !showTagPopover)}>+{hiddenTagCount}</button>
            {/if}
            {#if showTagPopover}
                <!-- 줄에서 가려진(+n) 태그들만 표시 -->
                <div class="tag-popover" role="dialog">
                    {#each searchTags.slice(searchTags.length - hiddenTagCount) as tag (tag)}
                        <button class="tag-chip" style="--tag-h: {tagHue(tag)}" title="태그 제거" on:click={() => removeTag(tag)}>{tag} ×</button>
                    {/each}
                </div>
            {/if}
        </div>
    {/if}

    {#if hasSearched}
        <!-- 검색 결과 헤더 (고정) -->
        {#if isSearching}
            <div class="search-status">검색 중…</div>
        {:else if searchResults.length === 0}
            <div class="search-status">검색 결과가 없습니다.
                <button class="search-clear" on:click={clearSearch} title="검색 닫기" aria-label="검색 닫기">&times;</button>
            </div>
        {:else}
            <div class="search-header">
                <span>글 {searchResults.length}개 · 일치 {searchResults.reduce((n, g) => n + g.matches.length, 0)}건</span>
                <button class="search-clear" on:click={clearSearch} title="검색 닫기" aria-label="검색 닫기">&times;</button>
            </div>
        {/if}
        <!-- 검색 결과 리스트 (스크롤) -->
        <div class="search-results">
            {#each searchResults as group}
                <div class="result-group">
                    <div class="result-file {group.is_hidden ? 'text-hidden' : ''}" title={group.file_path}>
                        {displayName(group.file_path)}
                        <span class="result-file-path">{group.file_path}</span>
                    </div>
                    {#each group.matches as m}
                        <button
                            class="result-line"
                            class:active={activeResultKey === `${group.file_path}:${m.line_num}`}
                            on:click={() => openSearchResult(group.file_path, m.line_num)}
                        >
                            <span class="result-linenum">L{m.line_num}</span>
                            <span class="result-text">{m.line_text}</span>
                        </button>
                    {/each}
                </div>
            {/each}
        </div>
    {:else}
        <!-- 섹션 아코디언: 헤더는 항상 보이고, 열린 섹션만 나머지 공간 차지 -->
        <div class="section-accordion" aria-label="글 목록" role="group">
            {#if $loading && !displayStructure.length}<p class="search-status">목록을 읽는 중…</p>{/if}
            {#each displayStructure as section}
                <div class="section-header" role="group"
                    data-drop-dir={`/${section.name}`}
                    class:active={activeSection === section.name}
                    class:drag-over-section={$dropTargetPath === `/${section.name}`}
                    on:contextmenu={(e) => onSectionContextMenu(e, section.name)}
                >
                    <button class="section-toggle" aria-expanded={activeSection === section.name} on:click={() => toggleSection(section.name)}>
                    <span class="section-arrow">{activeSection === section.name ? '\u25BC' : '\u25B6'}</span>
                    <span class="section-name" title={section.name || rootName}>{section.name || rootName}</span>
                    </button>
                    <span class="section-actions">
                        {#if !site.hugo_tools}
                            <button class="section-action-btn" title="이동·이름 변경" aria-label="이동·이름 변경"
                                disabled={!$current} on:click|stopPropagation={() => dialog.promptPath("move", $relativeFilePath)}>
                                <FolderInput size={13}/>
                            </button>
                        {/if}
                        <button
                            class="section-action-btn"
                            on:click|stopPropagation={() => createInSection(section.name, "File")}
                            title="새 글" aria-label="새 글"
                        >
                            <div class="w-3 h-3"><FilePlus size="100%" /></div>
                        </button>
                        <button
                            class="section-action-btn"
                            on:click|stopPropagation={() => createInSection(section.name, "Directory")}
                            title="새 폴더" aria-label="새 폴더"
                        >
                            <div class="w-3 h-3"><FolderPlus size="100%" /></div>
                        </button>
                        <button
                            class="section-action-btn"
                            on:click|stopPropagation={(e) => setSectionExpanded(e, section.name, true)}
                            title="모두 펼치기" aria-label="모두 펼치기"
                        >
                            <div class="w-3 h-3"><ChevronsUpDown size="100%" /></div>
                        </button>
                        <button
                            class="section-action-btn"
                            on:click|stopPropagation={(e) => setSectionExpanded(e, section.name, false)}
                            title="모두 접기" aria-label="모두 접기"
                        >
                            <div class="w-3 h-3"><ChevronsDownUp size="100%" /></div>
                        </button>
                    </span>
                </div>
                {#if activeSection === section.name}
                    <!-- 빈 배경 우클릭도 섹션 메뉴 (트리 항목의 우클릭은 전파가 막혀
                         여기 도달하지 않으므로, 도달한 것 = 빈 영역) -->
                    <!-- data-drop-dir: 빈 영역으로 드래그해도 섹션 루트에 드롭
                         (트리 항목은 자기 data-drop-dir이 우선 적용됨) -->
                    <div
                        class="section-content"
                        data-drop-dir={`/${section.name}`}
                        class:drag-over-root={$dropTargetPath === `/${section.name}`}
                        role="group"
                        on:contextmenu={(e) => onSectionContextMenu(e, section.name)}
                    >
                        <ul class="list-none p-0">
                            {#each section.children as node (node.name)}
                                <TreeNode path={"/" + section.name} {node} />
                            {:else}
                                <li class="search-status">{tagFilterPaths ? "일치하는 글이 없습니다." : "빈 폴더"}</li>
                            {/each}
                        </ul>
                    </div>
                {/if}
            {/each}
        </div>
    {/if}
</div>

<PathDialog bind:this={dialog} />

<!-- 트리 우클릭 컨텍스트 메뉴 -->
{#if $treeContextMenu}
    <div class="tree-context-menu fixed z-[100] modal-surface rounded shadow-lg text-xs min-w-[150px]"
         style="left: {Math.max(4, Math.min($treeContextMenu.x, window.innerWidth - 208))}px; top: {Math.max(4, Math.min($treeContextMenu.y, window.innerHeight - 244))}px; font-family: var(--font-ui);"
         role="menu">
        <!-- 대상 항목 표시 -->
        <div class="menu-header" title={$treeContextMenu.path}>
            {$treeContextMenu.isSection ? "🗂" : $treeContextMenu.isDir ? "📁" : "📄"} {$treeContextMenu.path.split("/").pop() || rootName}
        </div>
        <div class="border-t modal-divider"></div>
        {#if $treeContextMenu.isDir}
            <button class="w-full text-left px-3 py-1.5 btn-plain hover-surface" on:click={() => menuCreate("File")}>새 글</button>
            <button class="w-full text-left px-3 py-1.5 btn-plain hover-surface" on:click={() => menuCreate("Directory")}>새 폴더</button>
        {/if}
        {#if !$treeContextMenu.isSection}
            {#if $treeContextMenu.isDir}<div class="border-t modal-divider"></div>{/if}
            {#if !site.hugo_tools}
                <button class="w-full text-left px-3 py-1.5 btn-plain hover-surface" on:click={menuMove}>경로 이동</button>
            {/if}
            <button class="w-full text-left px-3 py-1.5 btn-plain hover-surface" on:click={menuRename}>이름 변경</button>
            <div class="border-t modal-divider"></div>
            <button class="w-full text-left px-3 py-1.5 btn-plain hover-surface text-danger" on:click={menuDelete}>삭제</button>
        {/if}
    </div>
{/if}

{#if pendingDelete}
    <ConfirmModal
        title={pendingDelete.directory ? "폴더 삭제" : "글 삭제"}
        message={pendingDelete.path + (pendingDelete.directory ? "\n이 폴더와 하위 글 및 첨부를 모두 삭제할까요?" : "\n이 글과 전용 첨부 폴더를 삭제할까요?")}
        confirmLabel="삭제"
        cancelLabel="취소"
        danger
        on:confirm={confirmDelete}
        on:cancel={() => (pendingDelete = null)}
    />
{/if}

<style>
    .section-accordion {
        flex: 1;
        display: flex;
        flex-direction: column;
        min-height: 0;
        overflow: hidden;
    }

    .section-header {
        display: flex;
        align-items: center;
        width: 100%;
        padding: 0.375rem 0.25rem;
        border: none;
        border-top: 1px solid var(--border-color);
        background: none;
        cursor: pointer;
        font-size: 0.8rem;
        font-weight: 600;
        opacity: 0.7;
        text-transform: uppercase;
        letter-spacing: 0.03em;
        box-shadow: none;
        flex-shrink: 0;
    }

    .section-header:first-child {
        border-top: none;
    }

    .section-header:hover {
        opacity: 1;
    }

    .section-header.active {
        opacity: 1;
        background-color: var(--button-hover-bg-color);
    }

    .section-arrow {
        font-size: 0.6rem;
        width: 1rem;
        flex-shrink: 0;
    }

    .section-toggle {
        flex: 1; min-width: 0; display: flex; align-items: center;
        text-align: left; padding: 2px; border: 0; background: transparent; box-shadow: none;
    }
    .section-name {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .section-actions {
        display: flex;
        gap: 0.125rem;
        opacity: .92;
        transition: opacity 0.15s;
    }

    .section-header:hover .section-actions {
        opacity: 1;
    }

    .section-action-btn {
        padding: 0.275rem;
        border: none;
        background: none;
        cursor: pointer;
        opacity: 0.85;
        border-radius: 0.25rem;
        box-shadow: none;
    }

    .section-action-btn:disabled { opacity: .35; cursor: default; }
    .section-action-btn:hover:not(:disabled) {
        opacity: 1;
        background-color: var(--button-hover-bg-color);
    }

    .section-content {
        flex: 1;
        overflow-y: auto;
        min-height: 0;
    }

    /* 컨텍스트 메뉴 헤더: 어떤 항목의 메뉴인지 표시 */
    .menu-header {
        padding: 0.35rem 0.75rem;
        font-family: var(--font-mono);
        font-weight: 700;
        opacity: 0.75;
        max-width: 240px;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    /* ── 태그 필터 ── */
    .tag-mode-btn {
        flex-shrink: 0;
        height: 100%;
        font-size: 10px;
        font-weight: 700;
        padding: 0 0.5rem;
        border-radius: 0.3rem;
        box-shadow: none;
    }
    .tag-mode-btn:disabled {
        opacity: 0.3;
        cursor: default;
    }
    /* 전체 제거: 파괴적 동작이므로 붉은 톤 (채도 낮게, 호버 시 진하게) */
    .tag-clear-btn:not(:disabled) {
        color: var(--error-color);
        opacity: 0.65;
    }
    .tag-clear-btn:not(:disabled):hover {
        opacity: 1;
        border-color: var(--error-color);
    }
    .tag-chips-wrap {
        position: relative;
        margin-bottom: 0.5rem;
    }
    .tag-chips {
        display: flex;
        gap: 4px;
        flex-wrap: nowrap;
        overflow: hidden;
        padding-right: 36px; /* [+n] 배지 자리 */
        min-height: 20px;
    }
    /* 태그별 색: 문자열 해시로 만든 --tag-h(hue) 기반 — 같은 태그는 항상 같은 색 */
    .tag-chip {
        font-size: 11px;
        line-height: 1.5;
        padding: 0 8px;
        border-radius: 999px;
        background-color: hsla(var(--tag-h), 65%, 50%, 0.16);
        color: hsl(var(--tag-h), 60%, 32%);
        border: 1px solid hsla(var(--tag-h), 60%, 45%, 0.35);
        box-shadow: none;
        white-space: nowrap;
        flex-shrink: 0;
    }
    .tag-chip:hover {
        border-color: hsl(var(--tag-h), 60%, 45%);
        background-color: hsla(var(--tag-h), 65%, 50%, 0.24);
    }
    :global(.dark) .tag-chip {
        color: hsl(var(--tag-h), 65%, 74%);
        border-color: hsla(var(--tag-h), 60%, 60%, 0.35);
    }
    :global(.dark) .tag-chip:hover {
        border-color: hsl(var(--tag-h), 60%, 60%);
    }
    .tag-more {
        position: absolute;
        right: 0;
        top: 0;
        font-size: 11px;
        line-height: 1.5;
        padding: 0 7px;
        border-radius: 999px;
        background-color: var(--tertiary-color);
        border: 1px solid var(--border-color);
        box-shadow: none;
    }
    /* [+n] 클릭 시 전체 태그 말풍선 */
    .tag-popover {
        position: absolute;
        top: calc(100% + 4px);
        right: 0;
        z-index: 40;
        display: flex;
        flex-wrap: wrap;
        gap: 4px;
        max-width: 100%;
        padding: 0.5rem;
        background-color: var(--popup-bg-color);
        border: 1px solid var(--border-color);
        border-radius: 0.5rem;
        box-shadow: var(--shadow-popup);
    }

    /* 섹션 루트로 드롭: 목록 영역 전체를 테두리로 표시 (배경은 생략 — 영역이 넓어 과함) */
    .drag-over-root {
        outline: 2px dashed var(--accent-color);
        outline-offset: -2px;
        border-radius: 4px;
    }

    /* 드롭 대상 섹션: 흐려지는 대신 뚜렷한 테두리 + 배경 강조로 표시 */
    .drag-over-section {
        outline: 2px dashed var(--accent-color);
        outline-offset: -2px;
        background-color: var(--button-hover-bg-color);
        opacity: 1;
    }

    /* ── Search Results ── */

    .search-results {
        flex: 1;
        overflow-y: auto;
        min-height: 0;
    }

    .search-status {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 0.25rem;
        font-size: 0.75rem;
        opacity: 0.6;
        flex-shrink: 0;
    }

    .search-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 0.35rem 0.25rem;
        font-size: 0.75rem;
        font-weight: 600;
        border-bottom: 1px solid var(--border-color);
        flex-shrink: 0;
    }

    .search-clear {
        border: 1px solid var(--border-color);
        background: none;
        cursor: pointer;
        font-size: 1rem;
        color: inherit;
        padding: 0 0.35rem;
        border-radius: 0.25rem;
        box-shadow: none;
        line-height: 1.2;
    }
    .search-clear:hover {
        background-color: rgba(128, 128, 128, 0.2);
        border-color: var(--hover-border-color);
    }

    .result-group {
        margin-bottom: 0.25rem;
    }

    .result-file {
        padding: 0.25rem;
        font-size: 0.8rem;
        font-weight: 600;
        opacity: 0.85;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }

    .result-file.text-hidden {
        color: var(--reverse-third-color);
        font-style: italic;
    }

    .result-file-path {
        font-weight: 400;
        opacity: 0.5;
        font-size: 0.7rem;
        margin-left: 0.25rem;
    }

    .result-line {
        display: flex;
        align-items: baseline;
        gap: 0.375rem;
        width: 100%;
        padding: 0.2rem 0.25rem 0.2rem 0.75rem;
        border: none;
        background: none;
        color: inherit;
        cursor: pointer;
        text-align: left;
        font-size: 0.78rem;
        border-radius: 0.2rem;
        box-shadow: none;
        transition: background-color 0.1s;
    }
    .result-line:hover {
        background-color: rgba(128, 128, 128, 0.15);
    }
    .result-line.active {
        background-color: rgba(13, 124, 135, 0.3);
    }
    .result-line:hover .result-linenum,
    .result-line.active .result-linenum {
        opacity: 0.8;
    }

    .result-linenum {
        flex-shrink: 0;
        opacity: 0.45;
        font-size: 0.7rem;
        min-width: 2rem;
    }

    .result-text {
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }
</style>
