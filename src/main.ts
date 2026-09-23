import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";

async function start() {
  // Outside Tauri (plain browser / screenshots) run against a fake backend.
  if (!("__TAURI_INTERNALS__" in window)) {
    const { installMock } = await import("./lib/mock");
    installMock();
  }
  mount(App, { target: document.getElementById("app")! });
}

void start();
