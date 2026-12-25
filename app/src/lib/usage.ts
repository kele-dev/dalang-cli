// The pure parts of the Pemakaian page: periods, day ranges, columns and number formats.
import type { CliId, UsageReport } from "./api";

export type Period = "today" | "7" | "30" | "all";
export const PERIODS: { id: Period; label: string; days: number | null }[] = [
  { id: "today", label: "Hari ini", days: 1 },
  { id: "7", label: "7 hari", days: 7 },
  { id: "30", label: "30 hari", days: 30 },
  { id: "all", label: "Semua", days: null },
];

const NUMBER = new Intl.NumberFormat("id-ID");
const COMPACT = new Intl.NumberFormat("id-ID", { notation: "compact", maximumFractionDigits: 1 });
const COST = new Intl.NumberFormat("id-ID", {
  style: "currency",
  currency: "USD",
  minimumFractionDigits: 4,
  maximumFractionDigits: 4,
});
const COST_TOTAL = new Intl.NumberFormat("id-ID", {
  style: "currency",
  currency: "USD",
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});

/** Unknown is "-", never 0. */
export const formatTokens = (n: number | null) => (n === null ? "-" : NUMBER.format(n));
export const compactTokens = (n: number) => COMPACT.format(n);
export const formatCost = (n: number | null) => (n === null ? "-" : COST.format(n));
/** 2 decimals from US$1 up, 4 below. */
export const formatCostTotal = (n: number | null) =>
  n === null ? "-" : (Math.abs(n) >= 1 ? COST_TOTAL : COST).format(n);

/** Unknown plus unknown stays unknown. */
export function addTokens(a: number | null, b: number | null): number | null {
  return a === null ? b : b === null ? a : a + b;
}

// Days are `YYYY-MM-DD` strings counted in UTC, so summer time cannot skip one.
const DAY_MS = 86_400_000;
const dayNumber = (day: string) => Date.parse(`${day}T00:00:00Z`) / DAY_MS;
const dayText = (n: number) => new Date(n * DAY_MS).toISOString().slice(0, 10);

const SHORT = new Intl.DateTimeFormat("id-ID", { day: "numeric", month: "short", timeZone: "UTC" });
const LONG = new Intl.DateTimeFormat("id-ID", { day: "numeric", month: "short", year: "numeric", timeZone: "UTC" });
export const formatDay = (day: string, withYear = false) =>
  (withYear ? LONG : SHORT).format(new Date(`${day}T00:00:00Z`));

/** One column of the chart: a day, or 7 or 28 days. */
export interface Bucket {
  from: string;
  to: string;
  runs: number;
  total: number | null;
  clis: Partial<Record<CliId, number>>;
}

/**
 * The columns of a report, oldest first, empty ones included. Groups are counted back from
 * today, so only the oldest one can be shorter.
 */
export function buckets(report: UsageReport): { size: 1 | 7 | 28; list: Bucket[] } {
  const until = dayNumber(report.until);
  const first = dayNumber(report.since ?? report.days[0]?.day ?? report.until);
  const span = Math.max(1, until - first + 1);
  const size = span <= 62 ? 1 : span <= 434 ? 7 : 28;
  const count = Math.ceil(span / size);
  const list: Bucket[] = Array.from({ length: count }, (_, i) => {
    const to = until - (count - 1 - i) * size;
    return { from: dayText(Math.max(first, to - size + 1)), to: dayText(to), runs: 0, total: null, clis: {} };
  });
  for (const d of report.days) {
    // A day after `until` (the clock was ahead when the run was recorded) goes into the last column.
    const index = Math.min(count - 1, count - 1 - Math.floor((until - dayNumber(d.day)) / size));
    const bucket = list[index];
    if (!bucket) continue;
    bucket.runs += d.runs;
    bucket.total = addTokens(bucket.total, d.total_tokens);
    for (const c of d.clis) {
      if (c.total_tokens !== null) bucket.clis[c.cli] = (bucket.clis[c.cli] ?? 0) + c.total_tokens;
    }
  }
  return { size, list };
}
