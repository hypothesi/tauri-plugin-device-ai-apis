<script>
   import StatusBadge from './status-badge.svelte';
   import { countAvailable } from '../../lib/capabilities.svelte.js';

   /**
    * @type {{
    *    title: string,
    *    description: string,
    *    featureKeys?: readonly string[],
    *    actions?: import('svelte').Snippet,
    * }}
    */
   let { title, description, featureKeys = [], actions } = $props();

   const count = $derived(featureKeys.length ? countAvailable(featureKeys) : null),
         tone = $derived.by(() => {
            if (!count) {
               return 'neutral';
            }

            if (count.available === count.total) {
               return 'success';
            }

            return count.available === 0 ? 'danger' : 'warning';
         });
</script>

<header class='pageHeader'>
   <div class='pageHeader-text'>
      <div class='pageHeader-titleRow'>
         <h1 class='pageHeader-title' tabindex='-1'>{title}</h1>
         {#if count}
            <StatusBadge
               {tone}
               label={`${count.available} of ${count.total} available on this device`}
            />
         {/if}
      </div>
      <p class='pageHeader-description'>{description}</p>
   </div>

   {#if actions}
      <div class='pageHeader-actions'>{@render actions()}</div>
   {/if}
</header>

<style lang='scss'>
   .pageHeader {
      display: flex;
      flex-wrap: wrap;
      align-items: flex-end;
      justify-content: space-between;
      gap: var(--space-3);

      &-text {
         display: flex;
         flex: 1 1 20rem;
         flex-direction: column;
         gap: var(--space-1);
      }

      &-titleRow {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-2) var(--space-3);
      }

      &-title {
         font-size: var(--font-size-2xl);
         font-weight: var(--font-weight-semibold);
         letter-spacing: -0.01em;

         // Focus lands here only programmatically after navigation; the heading is not a
         // control, so it needs no ring.
         &:focus {
            outline: none;
         }
      }

      &-description {
         max-width: 70ch;
         color: var(--color-text-muted);
         font-size: var(--font-size-lg);
      }

      &-actions {
         display: flex;
         gap: var(--space-2);
      }
   }
</style>
