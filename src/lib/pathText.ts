/** Names that are not valid UTF-8 arrive with each stray byte as a private-use character (U+10F700 + byte).
 *  They must go back to Rust unchanged, but on screen they show as the usual replacement character. */
const ESCAPED = /[\u{10F700}-\u{10F7FF}]/gu;

export function displayPath(path: string): string {
  return path.replace(ESCAPED, "�");
}
