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
    *    emptyIcon?: import('svelte').Component<any>,
    *    children: import('svelte').Snippet<[any]>,
    * }}
    */
   let { operation, emptyMessage, emptyIcon, children } = $props();
</script>

{#if operation.isPending}
   <p class='operationOutput-pending'>
      <LoaderCircle class='icon icon--spin' aria-hidden='true' />
      Waiting for <code>{operation.api}()</code>
   </p>
{:else if operation.error}
   <InlineError error={operation.error} />
{:else if operation.result !== null}
   {@render children(operation.result)}
{:else}
   <EmptyState icon={emptyIcon} message={emptyMessage} />
{/if}

<style lang='scss'>
   .operationOutput-pending {
      display: flex;
      align-items: center;
      justify-content: center;
      gap: var(--space-2);
      padding: var(--space-5) var(--space-4);
      border: 1px dashed var(--color-border-strong);
      border-radius: var(--radius-md);
      color: var(--color-text-muted);

      code {
         color: var(--color-text);
      }
   }
</style>
