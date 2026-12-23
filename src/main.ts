import { mount } from "svelte";
import "./app.css";
import Main from "./Main.svelte";
import Popover from "./Popover.svelte";

// Rust mở cửa sổ chính bằng index.html#<mục>; popover không có phần #.
mount(location.hash ? Main : Popover, { target: document.getElementById("app")! });
