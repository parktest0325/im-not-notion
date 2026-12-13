<script lang="ts">
    // B47. The same nodes handle keyboard, context menus and pointer drags on every connection.
    import { onDestroy } from "svelte";
    import { relativeFilePath, selectedCursor, draggingInfo, isEditingFileName, renamingPath, addToast, treeContextMenu } from "../stores";
    import { dropTargetPath, onNodePointerDown, HOVER_EXPAND_MS } from "./treeDrag";
    import { session } from "../workspace/session";
    import { childPath } from "../workspace/contentTree";
    import { describe } from "../workspace/api";
    import { NodeType, type FileSystemNode } from "../types/setting";
    import FolderClose from '../resource/InvaderClose.svelte';
    import FolderOpen from '../resource/InvaderOpen.svelte';

    export let path: string;
    export let node: FileSystemNode;
    const { site, tree, busy } = session();
    const { expanded } = tree;
    let isEditing = false;
    let editableName = "";
    let hoverTimer: ReturnType<typeof setTimeout> | undefined;
    $: filePath = childPath(path, node.name);
    $: directory = node.type_ === NodeType.Directory;
    $: opened = $expanded.has(filePath);

    function onFileClick() {
        selectedCursor.set(filePath);
        if (!directory) relativeFilePath.set(filePath);
        else if (site.hugo_tools) relativeFilePath.set(filePath + "/_index.md");
        else tree.expand(filePath, !opened);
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
    <div class="flex items-center" class:menu-target={$treeContextMenu?.path === filePath}>
        {#if directory}
            <button on:click={() => tree.expand(filePath, !opened)} aria-label={node.name + (opened ? " 접기" : " 펼치기")}
                aria-expanded={opened} class="cursor-pointer w-6 h-6 rounded shrink-0">
                {#if opened}<FolderOpen />{:else}<FolderClose />{/if}
            </button>
        {/if}
        {#if isEditing}
            <input use:selectName class="pl-2 pr-2 min-w-0" type="text" aria-label="이름 변경" bind:value={editableName}
                on:keydown={handleEdit} on:blur={finishEditing} />
        {:else}
            <button class="pl-2 pr-2 font-bold cursor-pointer flex-grow text-left overflow-hidden overflow-ellipsis whitespace-nowrap
                {$selectedCursor === filePath ? 'bg-selected-file' : ''} {node.is_hidden ? 'text-hidden' : ''}"
                title={filePath} aria-current={$relativeFilePath === filePath ? "page" : undefined}
                disabled={$busy} on:click={onFileClick}>
                {node.name}
            </button>
        {/if}
    </div>
    {#if directory && opened}
        <ul class="pl-4">
            {#each node.children as child (child.name)}
                <svelte:self path={filePath} node={child} />
            {/each}
        </ul>
    {/if}
</li>

<style>
    /* 트리 항목은 플랫하게 — 전역 버튼 스타일(둥근 테두리/그림자)이
       새어 들어와 어중간한 둥근 네모로 보이는 것 방지 */
    li :global(button) {
        border: none;
        background: none;
        box-shadow: none;
        border-radius: 3px;
        padding-top: 4px;
        padding-bottom: 4px;
        min-height: 28px;
    }
    li :global(button:hover) {
        border: none;
        background-color: var(--button-hover-bg-color);
    }

    /* 우클릭 메뉴의 대상 항목 표시 */
    .menu-target {
        outline: 1px solid var(--accent-color);
        outline-offset: -1px;
        border-radius: 3px;
        background-color: var(--button-hover-bg-color);
    }

    .bg-selected-file {
        background-color: var(--button-selected-bg-color);
        color: var(--button-selected-text-color);
    }
    .bg-selected-file:hover {
        background-color: var(--button-selected-bg-color);
    }
    /* 드롭 대상: 흐려지는 대신 뚜렷한 테두리 + 배경 강조로 표시 */
    .drag-over-target {
        outline: 2px dashed var(--accent-color);
        outline-offset: -2px;
        border-radius: 0.25rem;
        background-color: var(--button-hover-bg-color);
    }
    .dragging {
        opacity: 0.5;
    }
    .text-hidden {
        color: var(--reverse-third-color);
        font-style: italic;
    }
    .bg-selected-file.text-hidden {
        color: var(--reverse-third-color-selected);
    }
</style>