// B158, B159. Only the hovered or keyboard-focused visit owns a tooltip.
// A page change can reuse the same button for a different row.
let dismiss: (() => void) | undefined;

export function userAgentHint(button: HTMLButtonElement, value?: string) {
  return visitHint(button, value, "visit-user-agent", "User-Agent");
}

export function referrerHint(button: HTMLButtonElement, value?: string) {
  return visitHint(button, value, "visit-referrer", "Referer");
}

export function latestReferrerHint(button: HTMLButtonElement, value?: string) {
  return visitHint(button, value, "visit-referrer", "최근 방문의 Referer");
}

function visitHint(button: HTMLButtonElement, value: string | undefined, id: string, label: string) {
  let tip: HTMLDivElement | undefined;
  let timer: number | undefined;

  function close() {
    window.clearTimeout(timer);
    if (!tip) return;
    tip.remove();
    tip = undefined;
    dismiss = undefined;
    button.removeAttribute("aria-describedby");
    window.removeEventListener("keydown", key);
    window.removeEventListener("scroll", scroll, true);
    window.removeEventListener("resize", place);
    window.removeEventListener("blur", close);
  }

  function key(e: KeyboardEvent) {
    if (e.key === "Escape") close();
  }

  function scroll(e: Event) {
    if (e.target !== tip) place();
  }

  function place() {
    if (!tip) return;
    const box = button.getBoundingClientRect();
    const gap = 6, margin = 10;
    const width = window.innerWidth, height = window.innerHeight;
    if (!box.width || box.top >= height || box.bottom <= 0) return close();
    // Keep the next client label reachable when moving down the column.
    const edge = button.closest("td")?.getBoundingClientRect().left ?? box.left;
    tip.style.maxHeight = Math.max(0, height - 2 * margin) + "px";
    if (edge >= tip.offsetWidth + gap + margin) {
      tip.style.left = (edge - gap - tip.offsetWidth) + "px";
      const y = (box.top + box.bottom - tip.offsetHeight) / 2;
      tip.style.top = Math.max(margin, Math.min(y, height - margin - tip.offsetHeight)) + "px";
      return;
    }
    const below = height - box.bottom - gap - margin;
    const above = box.top - gap - margin;
    const up = above >= tip.offsetHeight || above > below;
    tip.style.maxHeight = Math.max(0, up ? above : below) + "px";
    tip.style.left = Math.max(margin, Math.min(box.right, width - margin) - tip.offsetWidth) + "px";
    tip.style.top = (up ? box.top - gap - tip.offsetHeight : box.bottom + gap) + "px";
  }

  function leave() {
    if (!tip) return;
    // Allow the pointer to cross the gap to select text or scroll a long value.
    window.clearTimeout(timer);
    timer = window.setTimeout(close, 140);
  }

  function show() {
    window.clearTimeout(timer);
    if (tip) return;
    dismiss?.();
    if (!value || button.getAttribute("aria-expanded") === "true") return;
    dismiss = close;
    tip = document.createElement("div");
    tip.className = "visit-header-hint";
    tip.id = id;
    tip.setAttribute("role", "tooltip");
    const title = document.createElement("strong");
    title.textContent = label;
    // The header comes from an untrusted visitor. Always render it as text.
    tip.append(title, document.createTextNode(value));
    // B169. Distinguish the full stored value from what a click will share.
    if (id === "visit-referrer" && button.hasAttribute("data-visit-link")) {
      const action = document.createElement("small");
      action.textContent = "클릭하면 도메인과 경로만 Google에서 검색합니다.";
      tip.append(action);
    }
    tip.addEventListener("mouseenter", () => window.clearTimeout(timer));
    tip.addEventListener("mouseleave", leave);
    document.body.append(tip);
    button.setAttribute("aria-describedby", tip.id);

    window.addEventListener("keydown", key);
    window.addEventListener("scroll", scroll, true);
    window.addEventListener("resize", place);
    window.addEventListener("blur", close);
    place();
  }

  button.addEventListener("mouseenter", show);
  button.addEventListener("mouseleave", leave);
  button.addEventListener("focus", show);
  button.addEventListener("blur", close);
  button.addEventListener("click", close);
  button.addEventListener("contextmenu", close);
  return {
    update(next?: string) {
      close();
      value = next;
    },
    destroy() {
      close();
      button.removeEventListener("mouseenter", show);
      button.removeEventListener("mouseleave", leave);
      button.removeEventListener("focus", show);
      button.removeEventListener("blur", close);
      button.removeEventListener("click", close);
      button.removeEventListener("contextmenu", close);
    },
  };
}
