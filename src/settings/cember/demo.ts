// Tarayıcı önizlemesi (pnpm dev) için örnek liste; uygulamada yüklenmez.
import type { NodeKind, Source } from './model';

let n = 0;
const src = (kind: NodeKind, name: string, icon: string, color: string, more: Partial<Source> = {}): Source => ({ key: `k${n}`, same: n++, kind, name, note: '', icon, color, drawn: false, closed: false, items: null, ...more });

const own = [
  src('action', "Zody'ye sor", 'spark', '#ffb65c'),
  src('auto', 'Oturumlar', 'pulse', '#ff9580'),
  src('auto', 'Projeler', 'folder', '#6fcfff'),
  src('auto', 'İstemler', 'quote', '#cba6ff', { closed: true }),
  src('action', 'Denetim Merkezi', 'gear', '#c5ccd9'),
];
const single = [src('folder', 'İndirilenler', 'down', '#ffd160'), src('folder', 'Belgeler', 'file', '#ffd160'), src('folder', 'Resimler', 'img', '#ffd160')];
const folders = [...single, src('group', 'Dosyalar', 'folder', '#ffd160', { items: single })];
const apps = ['Blender', 'Figma', 'Not Defteri', 'Terminal', 'Visual Studio Code', 'Windows Terminal'].map(name => src('app', name, 'box', '#6ea6ff', { note: name === 'Terminal' ? 'Araçlar' : '' }));

export const demoApps = (): Source[] => apps;
export const demoView = () => ({
  session: 0,
  broken: false,
  own,
  folders,
  items: [...own.slice(0, 3), apps[4]!, apps[1]!, folders[3]!, src('web', 'ornek.com', 'globe', '#62e0d0')],
});
