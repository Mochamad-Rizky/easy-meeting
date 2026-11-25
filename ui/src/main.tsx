import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import ControlPanel from "./ControlPanel";
import Overlay from "./Overlay";
import "./styles.css";

const isOverlay = getCurrentWindow().label === "overlay";
document.documentElement.classList.toggle("overlay-window", isOverlay);

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>{isOverlay ? <Overlay /> : <ControlPanel />}</React.StrictMode>,
);
