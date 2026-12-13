// CMS-12, B45. The shell knows only labels and opaque connection IDs.
import type { SavedSite } from "../types/generated";

export type ConnectionAction = "add" | "manage" | "retry" | { open: string };

export type ConnectionMenuState = {
  entries: SavedSite[];
  selected?: SavedSite;
  busy: boolean;
  error: string;
};

export function chooseConnection(entries: SavedSite[], preferred?: string) {
  if (preferred === undefined) return entries.find(item => item.recent);
  return entries.find(item => item.id === preferred);
}
