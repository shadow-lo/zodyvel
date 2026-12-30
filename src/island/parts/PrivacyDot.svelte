<script lang="ts">
  // Mikrofon ve kamera noktası: turuncu mikrofon, yeşil kamera, mavi ikisi birden. Yanınca bir kez belirir, sonra durur.
  import { FRESH_MS, type PrivacyState } from '../../lib/privacy';
  import { privacyLitAt } from '../../lib/privacy.svelte';
  import { usePixel } from '../../lib/pixel-look';

  let { tone, size = 6 }: { tone: PrivacyState; size?: number } = $props();
  const px = usePixel();
  const fresh = Date.now() - privacyLitAt() < FRESH_MS;
  const LABEL: Record<PrivacyState, string> = { mic: 'Mikrofon kullanımda', cam: 'Kamera kullanımda', both: 'Mikrofon ve kamera kullanımda' };
</script>

<i class="pv-dot" class:once={fresh} class:sq={px?.on} style:--pv="var(--pv-{tone})" style:width="{size}px" style:height="{size}px" role="img" aria-label={LABEL[tone]}></i>

<style>
  .pv-dot {
    display: block;
    flex: none;
    border-radius: 50%;
    background: var(--pv);
  }
  .sq {
    border-radius: 0;
  }
  .once {
    animation: pv-in 220ms var(--ease) both;
  }
  @keyframes pv-in {
    from {
      opacity: 0;
      transform: scale(0.2);
    }
  }
  :global(.reduce-motion) .once {
    animation: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .once {
      animation: none;
    }
  }
</style>
