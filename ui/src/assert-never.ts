/** Segnala al compilatore un caso non gestito di un'unione. */
export function assertNever(value: never): never {
  throw new Error(`Unhandled case: ${JSON.stringify(value)}`);
}
