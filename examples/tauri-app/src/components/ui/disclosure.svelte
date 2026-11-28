<script>
   import ChevronDown from '@lucide/svelte/icons/chevron-down';

   /** @type {{ summary: string, open?: boolean, children: import('svelte').Snippet }} */
   let { summary, open = $bindable(false), children } = $props();
</script>

<details class='disclosure' bind:open>
   <summary class='disclosure-summary'>
      <ChevronDown class='icon disclosure-chevron' aria-hidden='true' />
      {summary}
   </summary>
   <div class='disclosure-body'>
      {@render children()}
   </div>
</details>

<style lang='scss'>
   .disclosure {
      border-top: 1px solid var(--color-border);

      &-summary {
         display: flex;
         align-items: center;
         gap: var(--space-2);
         padding-top: var(--space-3);
         color: var(--color-text-muted);
         font-weight: var(--font-weight-medium);
         list-style: none;
         cursor: pointer;
         transition: color var(--duration-fast) var(--easing-standard);
         user-select: none;

         &::-webkit-details-marker {
            display: none;
         }

         @include hover {
            color: var(--color-text);
         }

         :global(.disclosure-chevron) {
            transform: rotate(-90deg);
            transition: transform var(--duration-fast) var(--easing-standard);
         }
      }

      &[open] &-summary :global(.disclosure-chevron) {
         transform: none;
      }

      &[open] &-body {
         @include enter;
      }

      &-body {
         display: flex;
         flex-direction: column;
         gap: var(--space-3);
         padding-top: var(--space-3);
      }
   }
</style>
