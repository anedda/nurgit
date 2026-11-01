import type { KeyboardEvent } from "react";
import { useT } from "../i18n/context";
import { ClearIcon, SearchIcon } from "./Icons";

interface Props {
  value: string;
  onChange: (value: string) => void;
  placeholder: string;
  /** Written inside the field, at the right (how many matches, or that there are none). */
  status?: string;
  /** Nothing matches: the border goes red. */
  none?: boolean;
  onKeyDown?: (e: KeyboardEvent<HTMLInputElement>) => void;
  /** A class on the input itself, to find it. */
  inputClass?: string;
}

/** A search or filter field: magnifier, text, the answer inside it, and a button to clear it. The same look in the history and the sidebar. */
export default function SearchField({ value, onChange, placeholder, status, none = false, onKeyDown, inputClass }: Props) {
  const t = useT();
  return (
    <div className={`search-field${none ? " none" : ""}`}>
      <SearchIcon />
      <input
        className={inputClass ? `search-input ${inputClass}` : "search-input"}
        type="text"
        value={value}
        placeholder={placeholder}
        aria-label={placeholder}
        spellCheck={false}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={onKeyDown}
      />
      {status && <span className="search-count" role="status">{status}</span>}
      {value !== "" && (
        <button type="button" className="search-clear" tabIndex={-1} title={t("search.clear")} aria-label={t("search.clear")} onClick={() => onChange("")}>
          <ClearIcon size={14} />
        </button>
      )}
    </div>
  );
}
