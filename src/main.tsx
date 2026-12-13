import React from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import App from "./App";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);

// Avisa a Tauri de que la interfaz ya está lista: cierra el splash y muestra la ventana.
invoke("app_ready").catch(() => {});
