import { useT } from "../i18n/context";
import { DEFAULT_SIDEBAR } from "../lib/sidebarModel";
import ChangesView from "./ChangesView";
import Sidebar from "./Sidebar";
import TabBar from "./TabBar";
import Toolbar from "./Toolbar";
import { branch, diff, groups, sections, selectedKey, tabs } from "./mock";

/** The changes view with sample data, reachable with `?layout`: to look at the design without a repository. */
export default function LayoutPreview() {
  const t = useT();
  return (
    <div className="workspace">
      <TabBar tabs={tabs.map((name) => ({ name, path: name }))} active={0} onSelect={() => {}} onClose={() => {}} onOpenRepo={() => {}} onHome={() => {}} />
      <Toolbar branch={branch} actionsEnabled />
      <div className="mainrow">
        <Sidebar sections={sections.map((s) => ({ ...s, title: t(`sb.${s.key}`) }))} state={DEFAULT_SIDEBAR} onChange={() => {}} />
        <div className="content">
          <div className="viewtabs" role="tablist">
            <button type="button" role="tab" aria-selected className="active">{t("tab.changes")}</button>
            <span className="previewnote">{t("layout.preview")}</span>
          </div>
            <ChangesView
              onFileMenu={() => {}}
              groups={groups}
              selectedKey={selectedKey}
              onSelect={() => {}}
              diff={{ kind: "ready", path: "src/App.tsx", area: "unstaged", diff }}
              busy={false}
              onStage={() => {}}
              onUnstage={() => {}}
              onUnstageAll={() => {}}
              onDiscard={() => {}}
              onRowsAction={() => {}}
              hasStaged
              onCommit={async () => false}
              loadLastMessage={async () => null}
              loadRecentMessages={async () => []}
            />
        </div>
      </div>
    </div>
  );
}
