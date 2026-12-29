import type { HostingService } from '../generated/api';

/** Nomi propri, uguali in ogni lingua. */
export const SERVICE_NAMES: Readonly<Record<HostingService, string>> = {
  github: 'GitHub',
  gitlab: 'GitLab',
};

/** Servizi in cui si entra con un codice. */
export const PUBLIC_SERVICES: readonly {
  readonly service: HostingService;
  readonly server: string;
}[] = [
  { service: 'github', server: 'https://github.com' },
  { service: 'gitlab', server: 'https://gitlab.com' },
];

/** Le regole di `ServerAddress` nel motore, in breve: qui servono a rispondere subito. */
const SERVER = /^(https:\/\/)?[a-z0-9-]+(\.[a-z0-9-]+)+(:\d+)?(\/[\w.~-]+)*\/?$/i;
/** Questo stesso computer: da qui il token non esce. */
const HERE = /^http:\/\/(localhost|127\.0\.0\.1)(:\d+)?\/?$/i;

export function isServerAddress(text: string): boolean {
  const address = text.trim();
  return SERVER.test(address) || HERE.test(address);
}

/** Chi risponde a un indirizzo scritto dall'utente: su un server aziendale c'è di solito GitLab. */
export function serviceAt(address: string): HostingService {
  return /^(https:\/\/)?github\.com\/?$/i.test(address.trim()) ? 'github' : 'gitlab';
}

/** Come si riconosce un server: `github.com`, senza il protocollo. */
export function serverName(server: string): string {
  return server.replace(/^https?:\/\//, '');
}
