<script lang="ts">
    // B47. The same nodes handle keyboard, context menus and pointer drags on every connection.
    import { createEventDispatcher, onDestroy } from "svelte";
    import { relativeFilePath, selectedCursor, draggingInfo, isEditingFileName, renamingPath, addToast, treeContextMenu } from "../stores";
    import { dropTargetPath, onNodePointerDown, HOVER_EXPAND_MS } from "./treeDrag";
    import { session } from "../workspace/session";
    import { childPath } from "../workspace/contentTree";
    import { describe } from "../workspace/api";
    import { NodeType, type FileSystemNode } from "../types/setting";
    import { ChevronDown, ChevronRight, Folder, FolderOpen, EyeOff, Lock } from "lucide-svelte";
    import MarkdownIcon from "../resource/MarkdownIcon.svelte";

    export let path: string;
    export let depth = 0;
    export let node: FileSystemNode;
    const dispatch = createEventDispatcher<{ open: void }>();
    const { tree, busy, tabs } = session();
    const { expanded } = tree;
    let isEditing = false;
    let editableName = "";
    let hoverTimer: ReturnType<typeof setTimeout> | undefined;
    $: filePath = childPath(path, node.name);
    $: directory = node.type_ === NodeType.Directory;
    $: opened = $expanded.has(filePath);

    // B77. Collapsing a folder keeps the current document or tool active.
    function onFileClick() {
        const target = tree.selectNode(filePath, directory);
        if (!target) return;
        relativeFilePath.set(target);
        tabs.select(null);
        if (!directory) dispatch("open");
    }

    function onContextMenu(event: MouseEvent) {
        event.preventDefault();
        event.stopPropagation();
        treeContextMenu.set({x: event.clientX, y: event.clientY, path: filePath, isDir: directory});
    }

    function finishEditing() {
        if (isEditing) {
            isEditing = false;
            isEditingFileName.set(false);
        }
    }

    async function handleEdit(event: KeyboardEvent) {
        if (event.key !== "Enter" && event.key !== "Escape") return;
        event.stopPropagation();
        event.preventDefault();
        finishEditing();
        if (event.key === "Escape" || !tree.canChange()) return;
        let name = editableName.trim();
        if (!name || name.includes("/") || name.includes("\\")) {
            addToast("파일이나 폴더 이름만 입력하세요.");
            return;
        }
        if (!directory && node.name.endsWith(".md") && !name.endsWith(".md")) name += ".md";
        try {
            await tree.move(filePath, childPath(path, name));
        } catch (error) { addToast(describe(error)); }
    }

    function selectName(input: HTMLInputElement) {
        input.focus();
        input.setSelectionRange(0, !directory && node.name.endsWith(".md") ? node.name.length - 3 : node.name.length);
    }

    $: if ($renamingPath === filePath && !isEditing) {
        renamingPath.set("");
        if (tree.canChange()) {
            isEditing = true;
            isEditingFileName.set(true);
            editableName = node.name;
        }
    }

    $: if ($draggingInfo && $dropTargetPath === filePath && directory && !opened) {
        if (!hoverTimer) hoverTimer = setTimeout(() => tree.expand(filePath, true), HOVER_EXPAND_MS);
    } else {
        clearTimeout(hoverTimer);
        hoverTimer = undefined;
    }
    onDestroy(() => {
        clearTimeout(hoverTimer);
        finishEditing();
    });
</script>

<li data-drop-dir={directory ? filePath : undefined}
    class:drag-over-target={$dropTargetPath === filePath}
    class:dragging={$draggingInfo?.path === filePath}
    on:pointerdown={(e) => { if (!$busy) onNodePointerDown(e, filePath); }}
    on:contextmenu={onContextMenu}>
    <div class="tree-row" style:--level={depth} class:menu-target={$treeContextMenu?.path === filePath}
        class:selected={$selectedCursor === filePath} class:text-hidden={node.is_hidden} class:text-protected={node.is_protected}>
        {#if directory}
            <button on:click={() => tree.expand(filePath, !opened)} aria-label={node.name + (opened ? " 접기" : " 펼치기")}
                aria-expanded={opened} class="disclosure">
                {#if opened}<ChevronDown size={15}/>{:else}<ChevronRight size={15}/>{/if}
            </button>
        {:else}
            <span class="spacer"></span>
        {/if}
        {#if isEditing}
            <input use:selectName type="text" aria-label="이름 변경" bind:value={editableName}
                on:keydown={handleEdit} on:blur={finishEditing} />
        {:else}
            <button class="node-name" title={filePath} aria-current={$relativeFilePath === filePath ? "page" : undefined}
                aria-expanded={directory ? opened : undefined} disabled={$busy} on:click={onFileClick}>
                {#if directory}
                    <span class="folder">{#if opened}<FolderOpen size={16}/>{:else}<Folder size={16}/>{/if}</span>
                {:else}
                    <MarkdownIcon />
                {/if}
                <span class="filename">{node.name}</span>
                <!-- B79. Show both flags when a private post or a draft is also locked. -->
                {#if node.is_protected}
                    <span class="publication protected" title="비밀번호로 보호된 글"><Lock size={12}/>보호</span>
                {/if}
                {#if node.is_hidden}
                    <span class="publication" title="목록에서 숨긴 글"><EyeOff size={13}/>숨김</span>
                {:else if node.is_draft}
                    <span class="publication" title="아직 게시하지 않은 글">초안</span>
                {/if}
            </button>
        {/if}
    </div>
    {#if directory && opened}
        <ul>
            {#each node.children as child (child.name)}
                <svelte:self path={filePath} node={child} depth={depth + 1} on:open />
            {/each}
        </ul>
    {/if}
</li>

<style>
    /* B50. Indent the contents, so the selection and drop target span the whole row. */
    .tree-row {
        display:flex;
        align-items:center;
        height:23px;
        padding:0 5px 0 min(100% - 90px,8px + var(--level) * 13px);
        font-size:13px;
        line-height:23px;
        color:var(--reverse-secondary-color);
    }
    .tree-row:hover, .menu-target { background:var(--list-hover); }
    .tree-row.selected { background:var(--list-selected); color:var(--list-selected-text); }
    button, .spacer {
        display:flex;
        align-items:center;
        flex:none;
        height:100%;
        border:none;
        padding:0;
        background:none;
        border-radius:0;
        color:inherit;
        font-style:inherit;
    }
    .disclosure, .spacer { width:17px; }
    .node-name { flex:1; min-width:0; gap:6px; text-align:left; }
    .node-name :global(svg) { flex:none; }
    .folder { color:var(--folder-icon); }
    .publication {
        display:inline-flex; align-items:center; gap:3px; flex-shrink:0;
        font-size:11px; font-style:normal; opacity:.88; padding-right:4px;
    }
    .filename { flex:1; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
    input { min-width:0; flex:1; padding:0 4px; height:22px; }
    .menu-target, .drag-over-target > .tree-row {
        outline:1px solid var(--accent-color);
        outline-offset:-1px;
    }
    .drag-over-target > .tree-row { background:var(--accent-tint); }
    .dragging { opacity:.5; }
    .tree-row.text-hidden { color:var(--reverse-third-color); font-style:italic; }
    .tree-row.selected.text-hidden { color:var(--reverse-third-color-selected); }
    .tree-row.text-protected .filename, .publication.protected { color:var(--protected-fg); }
    .publication.protected { opacity:1; }
    .tree-row.text-protected.selected .filename, .selected .publication.protected { color:var(--protected-selected); }
</style>