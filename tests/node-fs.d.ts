// Testler Node'da çalışır; projede @types/node yok. Yalnız kullanılan çağrıların imzası.
declare module 'node:fs' {
  export function readFileSync(path: URL | string, encoding: 'utf8'): string;
  export function readdirSync(path: URL | string, options: { recursive: true }): string[];
}
