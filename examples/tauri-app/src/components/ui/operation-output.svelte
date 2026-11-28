<script>
   import LoaderCircle from '@lucide/svelte/icons/loader-circle';

   import EmptyState from './empty-state.svelte';
   import InlineError from './inline-error.svelte';

   /**
    * The standard empty, loading, error and success states for one `Operation`.
    *
    * @type {{
    *    operation: import('../../lib/Operation.svelte.js').Operation<any>,
    *    emptyMessage: string,
    *    children: import('svelte').Snippet<[any]>,
    * }}
    */
   let { operation, emptyMessage, children } = $props();
</script>

{#if operation.isPending}
   <p class='operationOutput-pending'>
      <LoaderCircle class='icon icon--spin' aria-hidden='true' />
      Running <code>{operation.api}()</code>
   </p>
{:else if operation.error}
   <InlineError error={operation.error} />
{:else if operation.result !== null}
   {@render children(operation.result)}
{:else if emptyMessage}
   <EmptyState message={emptyMessage} />
{/if}

<style lang='scss'>
   .operationOutput-pending {
      display: flex;
      align-items: center;
      gap: var(--space-2);
      color: var(--area-strong);
      animation: fade-in var(--duration-normal) var(--easing-standard) backwards;

      code {
         font-size: var(--font-size-sm);
      }
   }
</style>
