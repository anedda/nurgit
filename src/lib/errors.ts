/** The code of an error that came from Rust (`CodedError`), or `undefined` for any other error. */
export const codeOf = (e: unknown): string | undefined => (typeof e === "object" && e !== null ? (e as { code?: string }).code : undefined);
