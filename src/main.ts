import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";

const target = document.getElementById("app");

if (!target) {
  throw new Error("Marquee failed to find the #app mount point.");
}

const app = mount(App, { target });

export default app;
