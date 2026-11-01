import { useState } from "react";
import { type Scope, type SearchIn } from "../api";
import { CalendarIcon, ChevronDownIcon, ChevronUpIcon } from "../components/Icons";
import SearchField from "../components/SearchField";
import { useT } from "../i18n/context";

/** A day typed in a date field ("2026-10-30", local time) as seconds since 1970: its first second, or its last (`end`). Empty: no limit. */
export function dayStart(day: string, end: boolean): number | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(day);
  if (!m) return null;
  const date = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3] as string) + (end ? 1 : 0));
  return Math.floor(date.getTime() / 1000) - (end ? 1 : 0);
}

/** What is typed in the bar of the history: the text, where to look, a stretch of time, and how the last search went. */
export function useSearchFields() {
  const [query, setQuery] = useState("");
  const [noMatch, setNoMatch] = useState(false);
  const [field, setField] = useState<SearchIn>("any");
  const [sinceDay, setSinceDay] = useState("");
  const [untilDay, setUntilDay] = useState("");
  // The date fields are out of the way until asked for (or until a period is chosen elsewhere, which fills them).
  const [datesOpen, setDatesOpen] = useState(false);
  const [searching, setSearching] = useState(false);
  const showDates = datesOpen || sinceDay !== "" || untilDay !== "";
  // A search needs a text (a search in the content needs nothing else) or a stretch of time.
  const canSearch = query.trim() !== "" || (field !== "content" && (sinceDay !== "" || untilDay !== ""));
  return { query, setQuery, noMatch, setNoMatch, field, setField, sinceDay, setSinceDay, untilDay, setUntilDay, datesOpen, setDatesOpen, searching, setSearching, showDates, canSearch };
}

export type SearchFields = ReturnType<typeof useSearchFields>;

interface Props {
  scope: Scope;
  onScope: (scope: Scope) => void;
  fields: SearchFields;
  /** Goes to the next match (or the previous one). */
  onSearch: (forward: boolean) => void;
  /** How many commits are selected together, when several are. */
  rangeCount: number | null;
  /** One commit is selected and nothing else: the bar says how to compare it. */
  compareHint: boolean;
  /** How many commits the history has, once it is read. */
  total: number | null;
}

/** The bar over the list of commits: which branches, the search and its arrows, and what is selected. */
export default function HistoryBar({ scope, onScope, fields, onSearch, rangeCount, compareHint, total }: Props) {
  const t = useT();
  const { query, setQuery, noMatch, setNoMatch, field, setField, sinceDay, setSinceDay, untilDay, setUntilDay, setDatesOpen, searching, showDates, canSearch } = fields;
  return (
    <div className="histbar">
      <label className="scope">
        <span className="muted">{t("hist.scope")}</span>
        <select value={scope} onChange={(e) => onScope(e.target.value as Scope)} aria-label={t("hist.scope")}>
          <option value="all">{t("hist.scopeAll")}</option>
          <option value="current">{t("hist.scopeCurrent")}</option>
        </select>
      </label>
      <span className="sep" aria-hidden />
      <SearchField
        inputClass="histsearch"
        value={query}
        placeholder={t(`hist.search.${field}`)}
        status={searching ? t("hist.searching") : noMatch ? t("hist.noMatch") : undefined}
        none={noMatch}
        onChange={(v) => {
          setQuery(v);
          setNoMatch(false);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            onSearch(!e.shiftKey);
          }
        }}
      />
      <select
        className="searchfield"
        value={field}
        onChange={(e) => {
          setField(e.target.value as SearchIn);
          setNoMatch(false);
        }}
        aria-label={t("hist.searchIn")}
        title={t("hist.searchIn")}
      >
        {(["any", "message", "author", "content"] as const).map((f) => (
          <option key={f} value={f}>{t(`hist.in.${f}`)}</option>
        ))}
      </select>
      {field !== "content" && (
        <button
          type="button"
          className="squarebtn"
          aria-pressed={showDates}
          title={t("hist.dates")}
          aria-label={t("hist.dates")}
          onClick={() => {
            // Closing them also drops the period: the search goes back to the whole repository.
            if (showDates) {
              setDatesOpen(false);
              setSinceDay("");
              setUntilDay("");
              setNoMatch(false);
            } else setDatesOpen(true);
          }}
        >
          <CalendarIcon />
        </button>
      )}
      {field !== "content" && showDates && (
        <span className="daterange" role="group" aria-label={t("hist.dates")}>
          <input type="date" value={sinceDay} max={untilDay || undefined} aria-label={t("hist.since")} title={t("hist.since")} onChange={(e) => (setSinceDay(e.target.value), setNoMatch(false))} />
          <span className="muted">–</span>
          <input type="date" value={untilDay} min={sinceDay || undefined} aria-label={t("hist.until")} title={t("hist.until")} onChange={(e) => (setUntilDay(e.target.value), setNoMatch(false))} />
        </span>
      )}
      {/* The arrows go through the matches of what is typed: nothing typed, nothing to go through. */}
      <div className="search-nav" role="group">
        <button type="button" className="squarebtn" disabled={!canSearch} title={t("hist.searchPrev")} aria-label={t("hist.searchPrev")} onClick={() => onSearch(false)}>
          <ChevronUpIcon />
        </button>
        <button type="button" className="squarebtn" disabled={!canSearch} title={t("hist.searchNext")} aria-label={t("hist.searchNext")} onClick={() => onSearch(true)}>
          <ChevronDownIcon />
        </button>
      </div>
      <span className="grow" />
      {rangeCount !== null && <span className="muted tabhint">{t("hist.rangeSelected", { count: rangeCount })}</span>}
      {compareHint && <span className="muted tabhint" title={t("hist.compareHintLong")}>{t("hist.compareHint")}</span>}
      {total !== null && <span className="muted histcount"><b>{total}</b> {t("hist.unit", { count: total })}</span>}
    </div>
  );
}
