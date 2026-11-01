/** The initials shown for an author: first letter of the first and the last word (`Valentino Anedda` is `VA`). */
export function initials(name: string): string {
  const words = name.trim().split(/\s+/).filter((w) => w !== "");
  if (words.length === 0) return "?";
  const letters = (w: string) => Array.from(w);
  const first = letters(words[0])[0];
  const second = words.length > 1 ? letters(words[words.length - 1])[0] : (letters(words[0])[1] ?? "");
  return (first + second).toUpperCase();
}

/** A hue (0-359) that is always the same for the same person, so the circles keep their colour. */
export function authorHue(key: string): number {
  let h = 0;
  for (const ch of key.toLowerCase()) h = (h * 31 + ch.codePointAt(0)!) % 360;
  return h;
}
