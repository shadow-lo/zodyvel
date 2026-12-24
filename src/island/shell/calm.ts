// Kendiliğinden çıkan sahneler (Noel ağacı, kış daveti) için: Windows rahatsız edilmek istiyor mu?
import { call } from '../../lib/ipc';

/** Tam ekran uygulama, sunum ya da sessiz saatler. */
export async function quiet(): Promise<boolean> {
  return (await call<boolean>('system_quiet')) === true || (await call<boolean>('sound_quiet')) === true;
}
