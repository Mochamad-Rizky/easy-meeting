import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import Overlay from "./overlay/Overlay";
import "./styles/tokens.css";
import "./styles/app.css";
import "./styles/overlay.css";

const isOverlay = getCurrentWindow().label === "overlay";
document.documentElement.classList.toggle("overlay-window", isOverlay);

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>{isOverlay ? <Overlay /> : <App />}</React.StrictMode>,
);
