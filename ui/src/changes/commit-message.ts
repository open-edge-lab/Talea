/** Testo di un commit, diviso come lo mostra il riquadro. */
export interface MessageParts {
  readonly subject: string;
  readonly body: string;
}

/** Il titolo è la prima riga; una riga vuota lo separa dalla descrizione. */
export function joinMessage({ subject, body }: MessageParts): string {
  return body.trim() === '' ? subject.trim() : `${subject.trim()}\n\n${body.trimEnd()}`;
}

export function splitMessage(message: string): MessageParts {
  const [subject = '', ...rest] = message.trim().split('\n');
  return { subject, body: rest.join('\n').replace(/^\n+/, '') };
}
