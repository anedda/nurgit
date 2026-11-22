import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { initConfigStore } from "./lib/configStore";
import "./settings";
import "./styles/00-tokens.css";
import "./styles/09-workspace.css";
import "./styles/10-toolbar.css";
import "./styles/11-sidebar.css";
import "./styles/12-content.css";
import "./styles/13-changes.css";
import "./styles/14-history.css";
import "./styles/15-diff.css";
import "./styles/16-staging.css";
import "./styles/17-menus-dialogs.css";
import "./styles/18-conflicts.css";
import "./styles/19-home.css";
import "./styles/20-tabs.css";
import "./styles/21-menubar.css";
import "./styles/22-search.css";
import "./styles/23-analysis.css";
import "./styles/24-gitactivity.css";
import "./App.css";

// The files of `~/.nurgit` are read before the window is drawn: the theme and the language are there from the first frame.
void initConfigStore().finally(() => {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
});
