import type { Parser } from '@lezer/common';

type Load = () => Promise<Parser>;

const javascript = async (dialect: string) =>
  (await import('@lezer/javascript')).parser.configure({ dialect });
const cpp: Load = async () => (await import('@lezer/cpp')).parser;
const html: Load = async () => (await import('@lezer/html')).parser;
const xml: Load = async () => (await import('@lezer/xml')).parser;
const yaml: Load = async () => (await import('@lezer/yaml')).parser;

/** Analizzatori per estensione. Ognuno viene scaricato solo quando serve. */
const BY_EXTENSION: Readonly<Record<string, Load>> = {
  js: () => javascript('jsx'),
  mjs: () => javascript('jsx'),
  cjs: () => javascript('jsx'),
  jsx: () => javascript('jsx'),
  ts: () => javascript('ts'),
  mts: () => javascript('ts'),
  cts: () => javascript('ts'),
  tsx: () => javascript('jsx ts'),
  json: async () => (await import('@lezer/json')).parser,
  css: async () => (await import('@lezer/css')).parser,
  html,
  htm: html,
  vue: html,
  svelte: html,
  xml,
  svg: xml,
  xaml: xml,
  csproj: xml,
  props: xml,
  md: async () => (await import('@lezer/markdown')).parser,
  yaml,
  yml: yaml,
  c: cpp,
  h: cpp,
  cc: cpp,
  cpp,
  cxx: cpp,
  hpp: cpp,
  ino: cpp,
  // Porta con sé parti di un editor: pesa più degli altri, ma arriva solo con un file C#.
  cs: async () => (await import('@replit/codemirror-lang-csharp')).csharpLanguage.parser,
  java: async () => (await import('@lezer/java')).parser,
  rs: async () => (await import('@lezer/rust')).parser,
  go: async () => (await import('@lezer/go')).parser,
  py: async () => (await import('@lezer/python')).parser,
  php: async () => (await import('@lezer/php')).parser,
};

/** Analizzatore adatto a un file, o `null` se il suo linguaggio non è fra quelli conosciuti. */
export function languageOf(path: string): Load | null {
  const name = path.slice(path.lastIndexOf('/') + 1);
  const extension = name.slice(name.lastIndexOf('.') + 1).toLowerCase();
  return Object.hasOwn(BY_EXTENSION, extension) ? (BY_EXTENSION[extension] ?? null) : null;
}
