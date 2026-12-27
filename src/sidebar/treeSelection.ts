// B90. The editor cursor stays on the open article during an explicit selection.
import { get, writable } from "svelte/store";
import { parentPath, roots } from "../workspace/contentTree";
import { addToast, selectedCursor, treeContextMenu } from "../stores";

export const selection = writable<Set<string> | null>(null);
let anchor = "";
export function resetSelection() {
    anchor = "";
    selection.set(null);
}
selectedCursor.subscribe(resetSelection);

const rows = (panel: HTMLElement) => Array.from(panel.querySelectorAll<HTMLElement>("[data-tree-path]:not([data-folder-file])"));
export const paths = (panel: HTMLElement) => rows(panel).map(row => row.dataset.treePath!);
// Keep only independent roots. Descendants can appear later through lazy SFTP loading.
export function owner(path: string, selected: Set<string> | null) {
    if (!selected?.size) return "";
    for (let p = path; p && p !== "/"; p = parentPath(p)) {
        if (selected.has(p)) return p;
    }
    return "";
}
export function selectPaths(items: Iterable<string>) {
    selection.set(new Set(roots([...items])));
}
export function targets(path: string) {
    const set = get(selection);
    return set && owner(path, set) ? [...set] : [path];
}

export function pick(event: MouseEvent, path: string) {
    const add = event.ctrlKey || event.metaKey;
    if (!add && !event.shiftKey) {
        resetSelection();
        return false;
    }
    const panel = (event.currentTarget as HTMLElement).closest<HTMLElement>(".section-content")!;
    const order = paths(panel);
    const cursor = get(selectedCursor);
    const next = new Set(get(selection) ?? (order.includes(cursor) ? [cursor] : []));
    if (event.shiftKey) {
        if (!order.includes(anchor)) anchor = order.includes(cursor) ? cursor : path;
        const a = order.indexOf(anchor), b = order.indexOf(path);
        if (!add) next.clear();
        for (const item of order.slice(Math.min(a,b), Math.max(a,b)+1)) next.add(item);
    } else {
        const parent = owner(path, next);
        if (parent && parent !== path) {
            if (get(selection)) {
                addToast("하위 항목을 따로 선택하려면 먼저 " + parent + " 선택을 해제하세요.", "info");
                return true;
            }
            next.delete(parent);
        }
        anchor = path;
        if (!next.delete(path)) next.add(path);
    }
    selectPaths(next);
    return true;
}

export const boxKey = "inn.tree.box";
export function marquee(panel: HTMLElement, enabled: boolean) {
    let cancel = () => {};
    function down(event: PointerEvent) {
        if (!enabled || event.button || !event.isPrimary || !(event.target instanceof Element)) return;
        // B90. Only the visible label and icons start moves. Both gutters select.
        if (event.target.closest("input, .disclosure, .filename, .publication, svg, .folder")) return;
        const rect = panel.getBoundingClientRect();
        if (event.clientX >= rect.left + panel.clientWidth) return;
        event.stopPropagation();
        cancel();
        const before = get(selection);
        const cursor = get(selectedCursor);
        const add = event.ctrlKey || event.metaKey;
        const startX = event.clientX - rect.left, startY = event.clientY - rect.top + panel.scrollTop;
        let x = event.clientX, y = event.clientY, frame = 0;
        const box = document.createElement("div");
        box.className = "tree-marquee";
        let items: {path:string; top:number; bottom:number}[] = [];
        let base: string[] = [];
        let previousRange = "";
        function draw() {
            const offset = rect.top - panel.scrollTop;
            const top = Math.min(startY, y - offset), bottom = Math.max(startY, y - offset);
            const endX = Math.max(0, Math.min(panel.clientWidth, x - rect.left));
            const t = Math.max(rect.top, top + offset);
            Object.assign(box.style, {
                left: rect.left + Math.min(startX, endX) + "px", top: t + "px",
                width: Math.max(1, Math.abs(endX - startX)) + "px",
                height: Math.max(0, Math.min(rect.bottom, bottom + offset) - t) + "px",
            });
            // Rows span the panel width. Publish only when crossing a row boundary.
            const first = items.findIndex(row => row.bottom > top);
            const last = items.findIndex(row => row.top >= bottom);
            const range = first + ":" + last;
            if (range === previousRange) return;
            previousRange = range;
            const next = new Set(base);
            if (first >= 0) {
                for (let i = first; i < (last < 0 ? items.length : last); i++) next.add(items[i].path);
            }
            selectPaths(next);
        }
        function scroll() {
            const old = panel.scrollTop;
            if (y < rect.top + 22) panel.scrollTop -= 8;
            else if (y > rect.bottom - 22) panel.scrollTop += 8;
            if (old !== panel.scrollTop) draw();
            frame = requestAnimationFrame(scroll);
        }
        function move(e: PointerEvent) {
            if (e.pointerId !== event.pointerId) return;
            if (!e.buttons) return cancel();
            x = e.clientX; y = e.clientY;
            if (!frame) {
                if (Math.hypot(x - event.clientX, y - event.clientY) < 5) return;
                treeContextMenu.set(null);
                panel.focus({preventScroll:true});
                items = rows(panel).map(row => {
                    const bounds = row.getBoundingClientRect();
                    const top = bounds.top - rect.top + panel.scrollTop;
                    return {path:row.dataset.treePath!, top, bottom:top + bounds.height};
                });
                if (add) base = before ? [...before] : items.some(i => i.path === cursor) ? [cursor] : [];
                document.body.appendChild(box);
                frame = requestAnimationFrame(scroll);
            }
            draw();
        }
        function finish() {
            cancelAnimationFrame(frame);
            box.remove();
            window.removeEventListener("pointermove", move);
            window.removeEventListener("pointerup", up);
            window.removeEventListener("pointercancel", cancel);
            window.removeEventListener("blur", cancel);
            window.removeEventListener("keydown", key, true);
            cancel = () => {};
        }
        function up(e: PointerEvent) {
            if (e.pointerId !== event.pointerId) return;
            if (frame) {
                anchor = [...(get(selection) ?? [])].pop() ?? "";
                const block = (click: MouseEvent) => { click.preventDefault(); click.stopImmediatePropagation(); };
                window.addEventListener("click", block, {capture:true, once:true});
                setTimeout(() => window.removeEventListener("click", block, true), 0);
            } else if (!(event.target as Element).closest(".tree-row")) resetSelection();
            finish();
        }
        function key(e: KeyboardEvent) {
            if (e.key === "Escape") { e.preventDefault(); cancel(); }
        }
        cancel = () => { if (frame) selection.set(before); finish(); };
        window.addEventListener("pointermove", move);
        window.addEventListener("pointerup", up);
        window.addEventListener("pointercancel", cancel);
        window.addEventListener("blur", cancel);
        window.addEventListener("keydown", key, true);
    }
    panel.addEventListener("pointerdown", down, true);
    return {
        update(value:boolean) { enabled = value; },
        destroy() { cancel(); panel.removeEventListener("pointerdown", down, true); },
    };
}
