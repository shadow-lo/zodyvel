import { describe, expect, it } from 'vitest';
import { setChannel, shownChannels } from '../src/settings/channels';
import { defaultSettings } from '../src/lib/types';

const hidden = Object.freeze({ on: false, discord: true, whatsapp: true });

describe('Discord ve WhatsApp seçimleri', () => {
  it('ana anahtar kapalıysa ikisi de kapalı görünür, kayıt değişmez', () => {
    expect(shownChannels(hidden)).toEqual({ discord: false, whatsapp: false });
    expect(shownChannels({ on: true, discord: true, whatsapp: false })).toEqual({ discord: true, whatsapp: false });
    expect(hidden).toEqual({ on: false, discord: true, whatsapp: true });
  });

  it('varsayılan ayarda hiçbiri açık görünmez', () => {
    expect(shownChannels(defaultSettings.calls!)).toEqual({ discord: false, whatsapp: false });
    expect(shownChannels(defaultSettings.messages!)).toEqual({ discord: false, whatsapp: false });
  });

  it('biri açılınca gizli kalmış öteki kendiliğinden açılmaz', () => {
    expect(setChannel(hidden, 'discord', true)).toEqual({ on: true, discord: true, whatsapp: false });
    expect(setChannel(hidden, 'whatsapp', true)).toEqual({ on: true, discord: false, whatsapp: true });
  });

  it('açık olan öteki korunur, sonuncusu kapanınca ana anahtar da kapanır', () => {
    const both = setChannel({ on: true, discord: true, whatsapp: false }, 'whatsapp', true);
    expect(both).toEqual({ on: true, discord: true, whatsapp: true });
    const one = setChannel(both, 'discord', false);
    expect(one).toEqual({ on: true, discord: false, whatsapp: true });
    expect(setChannel(one, 'whatsapp', false)).toEqual({ on: false, discord: false, whatsapp: false });
  });

  it('metni gizle seçimi korunur, verilen kayda dokunulmaz', () => {
    const saved = Object.freeze({ on: false, discord: true, whatsapp: true, hideText: true });
    expect(setChannel(saved, 'discord', true)).toEqual({ on: true, discord: true, whatsapp: false, hideText: true });
    expect(saved).toEqual({ on: false, discord: true, whatsapp: true, hideText: true });
  });
});
