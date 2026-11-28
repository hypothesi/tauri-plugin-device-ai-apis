<script>
   /**
    * A small "on air" indicator for an open microphone. The plugin reports no audio level,
    * so the bars show that the session is live, not how loud the input is.
    *
    * @type {{ label?: string }}
    */
   let { label = 'Microphone open' } = $props();

   const BARS = 5;
</script>

<span class='signal' role='img' aria-label={label}>
   {#each { length: BARS }, index (index)}
      <span class='signal-bar' style:animation-delay={`${index * -0.18}s`}></span>
   {/each}
</span>

<style lang='scss'>
   .signal {
      display: inline-flex;
      align-items: center;
      gap: 2px;
      height: 1rem;

      &-bar {
         width: 3px;
         height: 100%;
         border-radius: 1px;
         background: var(--area-solid);
         transform-origin: center;
         animation: signal var(--duration-signal) ease-in-out infinite;
      }
   }

   @keyframes signal {
      0%,
      100% {
         transform: scaleY(0.3);
      }

      50% {
         transform: scaleY(1);
      }
   }

   @media (prefers-reduced-motion: reduce) {
      .signal-bar {
         transform: scaleY(0.7);
         animation: none;
      }
   }
</style>
