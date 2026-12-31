// Gösterge kartlarının ortak verisi ve işleri: girdi `wd`'den, seçim `widgets_gauges` ile yazılır.
import { call } from '../lib/ipc';
import type { RailRing } from '../lib/types';
import { openSession, openTab, wd } from './data.svelte';
import type { Gauge, GaugeInput, GaugePrefs } from './gauges';
import { aiTarget, type AiId } from './rail/ai';
import { railPrefs } from './rail/kinds';

const EMPTY = railPrefs({});

export const gaugeInput = (): GaugeInput => ({
  prefs: wd.gauges,
  rail: wd.rail ?? EMPTY,
  load: wd.systemOn ? wd.load : null,
  agents: wd.agentsOn ? wd.agents : [],
  accounts: wd.limits,
  now: wd.now,
  modules: { agents: wd.agentsOn, system: wd.systemOn, noAi: wd.noAi },
});

/** Raydaki gibi: AI halkası son oturumunu öne getirir (onay bekliyorsa ada açılır), ötekiler adada Bilgisayar'ı açar. */
export function pressGauge(g: Gauge): void {
  if (!g.ai) return openTab('pc');
  const input = gaugeInput();
  const session = aiTarget(g.id as AiId, { ...input, prefs: input.rail });
  if (session) void openSession(session);
  else openTab('ai');
}

/** Hangi halkalar ve ortaları; ayar olayı dönene kadar ekranda bu durur. */
export function saveGauges(change: { rings?: RailRing[]; face?: GaugePrefs['face'] }): void {
  wd.gauges = { ...wd.gauges, ...change };
  void call('widgets_gauges', { change });
}
