<script>
   import { formatPercent } from '../../lib/format.js';

   /** @type {{ label: string, value: number }} */
   let { label, value } = $props();
</script>

<div class='meter'>
   <span class='meter-label'>{label}</span>
   <span class='meter-track' aria-hidden='true'>
      <span class='meter-fill' style:transform={`scaleX(${Math.min(Math.max(value, 0), 1)})`}></span>
   </span>
   <span class='meter-value'>{formatPercent(value)}</span>
</div>

<style lang='scss'>
   .meter {
      display: grid;
      grid-template-columns: minmax(6rem, 1fr) minmax(4rem, 2fr) 3rem;
      align-items: center;
      gap: var(--space-3);

      &-label {
         overflow: hidden;
         text-overflow: ellipsis;
         white-space: nowrap;
      }

      &-track {
         overflow: hidden;
         height: 0.375rem;
         border-radius: var(--radius-pill);
         background: var(--color-neutral-subtle);
      }

      &-fill {
         display: block;
         height: 100%;
         background: var(--area-solid);
         transform-origin: left;
         transition: transform var(--duration-normal) var(--easing-standard);
         animation: grow-inline calc(var(--duration-enter) * 2) var(--easing-standard) var(--enter-delay, 0ms) backwards;
      }

      &-value {
         color: var(--color-text-muted);
         font-size: var(--font-size-sm);
         font-variant-numeric: tabular-nums;
         text-align: end;
      }
   }
</style>
