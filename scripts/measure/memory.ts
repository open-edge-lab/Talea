import { execFileSync } from 'node:child_process';

/** Memoria privata, in byte, di un processo e di tutti i suoi discendenti. */
export function memoryOfTree(root: number): number {
  const all = processes();
  const parents = new Map(all.map(({ pid, parent }) => [pid, parent]));
  const belongs = (pid: number): boolean => {
    const parent = parents.get(pid);
    return pid === root || (parent !== undefined && parent !== pid && belongs(parent));
  };
  return sum(all.filter(({ pid }) => belongs(pid)));
}

export function memoryOf(wanted: number): number {
  return sum(processes().filter(({ pid }) => pid === wanted));
}

function sum(found: readonly ProcessInfo[]): number {
  return found.reduce((total, { bytes }) => total + bytes, 0);
}

interface ProcessInfo {
  readonly pid: number;
  readonly parent: number;
  readonly bytes: number;
}

const WINDOWS_COMMAND =
  'Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,PrivatePageCount | ' +
  'ForEach-Object { "$($_.ProcessId) $($_.ParentProcessId) $($_.PrivatePageCount)" }';

function processes(): readonly ProcessInfo[] {
  const isWindows = process.platform === 'win32';
  const output = isWindows
    ? run('powershell.exe', ['-NoProfile', '-Command', WINDOWS_COMMAND])
    : run('ps', ['-A', '-o', 'pid=,ppid=,rss=']);
  // `ps` conta in kilobyte.
  const unit = isWindows ? 1 : 1024;
  return output.split('\n').map((line) => {
    const [pid = 0, parent = 0, amount = 0] = line.trim().split(/\s+/).map(Number);
    return { pid, parent, bytes: amount * unit };
  });
}

function run(program: string, args: readonly string[]): string {
  return execFileSync(program, args, { encoding: 'utf8', windowsHide: true }).trim();
}
