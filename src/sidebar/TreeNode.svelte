<script lang="ts">
    // B47. The same nodes handle keyboard, context menus and pointer drags on every connection.
    import { createEventDispatcher, onDestroy } from "svelte";
    import { get } from "svelte/store";
    import { relativeFilePath, selectedCursor, draggingInfo, isEditingFileName, renamingPath, addToast, treeContextMenu } from "../stores";
    import { dropTargetPath, onNodePointerDown, HOVER_EXPAND_MS } from "./treeDrag";
    import { selection, pick, targets, owner, resetSelection } from "./treeSelection";
    import { session } from "../workspace/session";
    import { childPath } from "../workspace/contentTree";
    import { describe } from "../workspace/api";
    import { NodeType, type FileSystemNode } from "../types/setting";
    import { ChevronDown, ChevronRight, Folder, FolderOpen, FileCog } from "lucide-svelte";
    import MarkdownIcon from "../resource/MarkdownIcon.svelte";
    import PostLabel from "./PostLabel.svelte";

    export let path: string;
    export let depth = 0;
    export let node: FileSystemNode;
    const dispatch = createEventDispatcher<{ open: void }>();
    const { tree, busy, tabs, folderDialog } = session();
    const { expanded } = tree;
    let disposed = false;
    let isEditing = false;
    let editableName = "";
    let hoverTimer: ReturnType<typeof setTimeout> | undefined;
    $: filePath = childPath(path, node.name);
    $: directory = node.type_ === NodeType.Directory;
    $: opened = $expanded.has(filePath);
    $: folderFile = !directory && tree.isFolderFile(filePath);

    // B77. Collapsing a folder keeps the current document or tool active.
    $: root = owner(filePath, $selection);
    $: inherited = !!root && root !== filePath;
    $: chosen = $selection ? !!root : $selectedCursor === filePath;
    async function onFileClick(event: MouseEvent) {
        if (folderFile) resetSelection();
        else if (pick(event, filePath)) return;
        // B190. A delayed folder load must not steal focus after a tool switch or multi-select.
        const previousTool = get(tabs.active);
        const target = await tree.selectNode(filePath, directory);
        if (!target || disposed || $selection || previousTool !== get(tabs.active) || get(folderDialog) !== null) return;
        relativeFilePath.set(target);
        tabs.select(null);
        if (!directory) dispatch("open");
    }

    function pointerDown(e: PointerEvent) {
        if (folderFile) { e.stopPropagation(); return; }
        if (!$busy && !(e.target as Element).closest(".disclosure"))
            onNodePointerDown(e, targets(filePath));
    }

    function onContextMenu(event: MouseEvent) {
        event.preventDefault();
        event.stopPropagation();
        if (folderFile) {
            resetSelection();
            treeContextMenu.set({x: event.clientX, y: event.clientY, path: filePath, isDir: false});
            return;
        }
        if (!chosen) selection.set(new Set([filePath]));
        treeContextMenu.set({x: event.clientX, y: event.clientY, path: root || filePath, isDir: directory || inherited});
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
        if (!folderFile && tree.canChange()) {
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
        disposed = true;
        clearTimeout(hoverTimer);
        finishEditing();
    });
</script>

<li data-drop-dir={directory ? filePath : undefined}
    class:drag-over-target={$dropTargetPath === filePath}
    class:dragging={!!$draggingInfo && ($draggingInfo.path === filePath || (chosen && $selection?.has($draggingInfo.path)))}
    on:pointerdown={pointerDown}
    on:contextmenu={onContextMenu}>
    <div class="tree-row" style:--level={depth} class:menu-target={$treeContextMenu?.path === filePath}
        data-tree-path={filePath} data-folder-file={folderFile || undefined} class:selected={chosen} class:inherited>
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
                {:else if folderFile}
                    <FileCog size={16} />
                {:else}
                    <MarkdownIcon />
                {/if}
                <PostLabel name={node.name} hidden={node.is_hidden} draft={node.is_draft}
                    lock={node.lock} selected={chosen && !inherited}/>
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
        position:relative;
        --indent:clamp(0px,8px + var(--level) * 13px,100% - 166px);
        padding:0 0 0 var(--indent);
        font-size:13px;
        line-height:23px;
        color:var(--reverse-secondary-color);
    }
    .tree-row:hover, .menu-target { background:var(--list-hover); }
    .tree-row.selected { background:var(--list-selected); color:var(--list-selected-text); }
    .tree-row.inherited {
        background:color-mix(in srgb, var(--list-selected) 65%, transparent);
        color:var(--reverse-secondary-color);
        box-shadow:inset 2px 0 var(--accent-color);
    }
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
    /* B90. Extend ordinary clicks into the indent without covering the disclosure. */
    .disclosure { position:relative; z-index:1; }
    .node-name { position:static; flex:1; min-width:0; gap:6px; padding-right:12px; text-align:left; }
    .node-name::before {
        content:"";
        position:absolute;
        inset:0 auto 0 0;
        width:calc(var(--indent) + 17px);
    }
    .node-name :global(svg) { flex:none; }
    .node-name :global(.post-label) { overflow:hidden; }
    .node-name :global(.filename) { flex:0 1 auto; margin-right:auto; }
    .folder { color:var(--folder-icon); }
    [data-folder-file]:not(.selected) .node-name { color:var(--muted-fg); }
    input { min-width:0; flex:1; padding:0 4px; height:22px; }
    .menu-target, .drag-over-target > .tree-row {
        outline:1px solid var(--accent-color);
        outline-offset:-1px;
    }
    .drag-over-target > .tree-row { background:var(--accent-tint); }
    .dragging { opacity:.5; }
</style>