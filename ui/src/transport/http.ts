import { type RawAnswer, type Result, receive, type Transport, transportOver } from './transport';

/**
 * Collegamento usato dal browser: chiama il servizio locale con il token di sessione.
 *
 * `onSessionLost` viene chiamata quando il servizio non riconosce più il token, per esempio dopo
 * un riavvio.
 */
export function httpTransport(sessionToken: string, onSessionLost: () => void): Transport {
  return transportOver(async (name, input) => {
    const answer = await post(`/api/operations/${name}`, input, {
      Authorization: `Bearer ${sessionToken}`,
    });
    if (answer.status === 401) {
      onSessionLost();
    }
    return answer;
  });
}

/** Scambia il codice monouso del link di accesso con un token di sessione. */
export function exchangeLoginCode(code: string): Promise<Result<SessionGrant>> {
  return receive(() => post('/api/session', { code }, {}), isSessionGrant);
}

interface SessionGrant {
  readonly sessionToken: string;
}

function isSessionGrant(content: unknown): content is SessionGrant {
  return (
    typeof content === 'object' &&
    content !== null &&
    'sessionToken' in content &&
    typeof content.sessionToken === 'string'
  );
}

async function post(
  path: string,
  body: unknown,
  headers: Readonly<Record<string, string>>,
): Promise<RawAnswer & { readonly status: number }> {
  const response = await fetch(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', ...headers },
    body: JSON.stringify(body),
  });
  const content: unknown = await response.json();
  return { succeeded: response.ok, status: response.status, content };
}
