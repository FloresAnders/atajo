import type { Issue } from "../../types";

export type FieldIssues = Map<string, string>;

export function groupIssues(issues: Issue[]): FieldIssues {
  const grouped: FieldIssues = new Map();
  for (const issue of issues) {
    if (!grouped.has(issue.field)) {
      grouped.set(issue.field, issue.message);
    }
  }
  return grouped;
}

export function issueFor(fields: FieldIssues, field: string): string | undefined {
  return fields.get(field);
}

export function automationIssues(issues: Issue[], automationId: string): Issue[] {
  return issues.filter((issue) => issue.automationId === automationId);
}
