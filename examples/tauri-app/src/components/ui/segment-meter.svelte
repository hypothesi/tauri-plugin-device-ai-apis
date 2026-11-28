<script>
   /**
    * A row of equal segments for a count out of a small total, such as features available
    * or tests passed. Each segment has its own tone so a mix of outcomes stays readable.
    *
    * @type {{
    *    segments: readonly {
    *       key: string,
    *       tone: 'on' | 'off' | 'success' | 'danger' | 'warning' | 'pending',
    *       area?: string,
    *    }[],
    *    label: string,
    * }}
    */
   let { segments, label } = $props();
</script>

<span class='segmentMeter' role='img' aria-label={label}>
   {#each segments as segment, index (segment.key)}
      <span
         class={['segmentMeter-segment', `segmentMeter-segment--${segment.tone}`, segment.area && `area--${segment.area}`]}
         style:--segment-index={index}
      ></span>
   {/each}
</span>

<style lang='scss'>
   .segmentMeter {
      display: inline-flex;
      gap: 3px;

      &-segment {
         width: 0.75rem;
         height: 0.375rem;
         border-radius: 1px;
         background: var(--color-border-strong);
         transition: background-color var(--duration-normal) var(--easing-standard);

         @include pop(calc(var(--duration-stagger) * var(--segment-index, 0)));

         &--on {
            background: var(--area-solid);
         }

         &--success {
            background: var(--color-success);
         }

         &--danger {
            background: var(--color-danger);
         }

         &--warning {
            background: var(--color-warning);
         }

         &--pending {
            background: var(--color-neutral-subtle);
         }
      }
   }
</style>
