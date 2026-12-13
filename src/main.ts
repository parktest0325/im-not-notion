import "./styles.css";
import "./app.css"
import App from "./workspace/WorkspaceHost.svelte";

const app = new App({
  target: document.getElementById("app")!,
});

export default app;
