// CMS-12, B45. Exercise the same startup and menu selection code as WorkspaceHost.
import { after, test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "vite";

const vite = await createServer({
  configFile: false,
  server: { middlewareMode: true, hmr: false, ws: false, watch: null },
  optimizeDeps: { noDiscovery: true },
  appType: "custom",
});
after(() => vite.close());
const { chooseConnection } = await vite.ssrLoadModule("/src/workspace/connections.ts");

const menu = [
  { id: "hugo", name: "Blog", recent: false, preview_url: "http://127.0.0.1:1313/" },
  { id: "ssh", name: "Blog", recent: true },
  { id: "notes", name: "Markdown", recent: false },
];

test("B45 startup opens the last successful site by ID regardless of name, order or transport", () => {
  for (const active of menu) {
    const entries = menu.map(item => ({ ...item, recent: item.id === active.id }));
    assert.equal(chooseConnection(entries).id, active.id);
  }
});

test("B45 selecting another site and retrying do not rewrite startup history", () => {
  assert.equal(chooseConnection(menu, "notes"), menu[2]);
  assert.equal(chooseConnection(menu, "hugo"), menu[0]);
  assert.equal(chooseConnection(menu), menu[1]);
});

test("B45 new clients, deleted sites and cancelled setup never select an arbitrary server", () => {
  assert.equal(chooseConnection([]), undefined);
  assert.equal(chooseConnection(menu.filter(item => !item.recent)), undefined);
  assert.equal(chooseConnection(menu, "deleted"), undefined);
  assert.equal(chooseConnection(menu, ""), undefined);
});
