import { Badge, Tab, TabList, TabPanel, Tabs } from "@workers-comp/ui";
import type { BadgeStatus } from "@workers-comp/ui";
import { type Outcome, tasks } from "~/data";

export const statusFor: Record<Outcome, BadgeStatus> = {
  merged: "open",
  research: "pending",
  "on hold": "on-hold",
  "not merged": "denied",
  "no gain": "closed",
  dropped: "closed",
};

const filters: { value: string; label: string; match: (o: Outcome) => boolean }[] = [
  { value: "all", label: "All", match: () => true },
  { value: "merged", label: "Merged", match: (o) => o === "merged" },
  { value: "research", label: "Research", match: (o) => o === "research" },
  { value: "rejected", label: "Rejected or no gain", match: (o) => o !== "merged" && o !== "research" },
];

export function TaskLedger() {
  return (
    <Tabs defaultValue="all" className="tabs-block">
      <TabList aria-label="Filter tasks">
        {filters.map((f) => (
          <Tab key={f.value} value={f.value}>
            {f.label} ({tasks.filter((t) => f.match(t.outcome)).length})
          </Tab>
        ))}
      </TabList>
      {filters.map((f) => (
        <TabPanel key={f.value} value={f.value}>
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>Task</th>
                  <th>What</th>
                  <th>Outcome</th>
                  <th>Result</th>
                </tr>
              </thead>
              <tbody>
                {tasks.filter((t) => f.match(t.outcome)).map((t) => (
                  <tr key={t.id}>
                    <td className="mono">{t.id}</td>
                    <td>
                      {t.title}
                      {t.by && <div className="muted" style={{ fontSize: "0.8125rem" }}>added by {t.by}</div>}
                    </td>
                    <td><Badge status={statusFor[t.outcome]}>{t.outcome}</Badge></td>
                    <td>{t.note}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </TabPanel>
      ))}
    </Tabs>
  );
}
