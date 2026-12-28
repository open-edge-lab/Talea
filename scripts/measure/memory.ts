import { execFileSync } from 'node:child_process';

/** Memoria privata, in byte, di un processo e di tutti i suoi discendenti. */
export function memoryOfTree(root: number): number {
  const all = processes();
  const known = new Map(all.map((process) => [process.pid, process]));
  const belongs = (process: ProcessInfo): boolean => {
    if (process.pid === root) {
      return true;
    }
    // Windows riusa i numeri: chi ha quello del genitore, ma è nato dopo, è un altro programma.
    const parent = known.get(process.parent);
    return parent !== undefined && parent.age > process.age && belongs(parent);
  };
  return sum(all.filter(belongs));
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
  /** Da quanto è acceso. L'unità cambia con il sistema, e serve solo per confrontarli. */
  readonly age: number;
}

const WINDOWS_COMMAND =
  'Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,PrivatePageCount,CreationDate | ' +
  'ForEach-Object { "$($_.ProcessId) $($_.ParentProcessId) $($_.PrivatePageCount) $(-$_.CreationDate.Ticks)" }';

function processes(): readonly ProcessInfo[] {
  const isWindows = process.platform === 'win32';
  const output = isWindows
    ? run('powershell.exe', ['-NoProfile', '-Command', WINDOWS_COMMAND])
    : run('ps', ['-A', '-o', 'pid=,ppid=,rss=,etimes=']);
  // `ps` conta in kilobyte.
  const unit = isWindows ? 1 : 1024;
  return output.split('\n').map((line) => {
    const [pid = 0, parent = 0, amount = 0, age = 0] = line.trim().split(/\s+/).map(Number);
    return { pid, parent, bytes: amount * unit, age };
  });
}

function run(program: string, args: readonly string[]): string {
  return execFileSync(program, args, { encoding: 'utf8', windowsHide: true }).trim();
}
