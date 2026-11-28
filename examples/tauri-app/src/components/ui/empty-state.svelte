<script>
   /**
    * @type {{ icon?: import('svelte').Component<any>, message: string, children?: import('svelte').Snippet }}
    */
   let { icon: IconComponent, message, children } = $props();
</script>

<div class='emptyState'>
   {#if IconComponent}
      <IconComponent size={20} aria-hidden='true' />
   {/if}
   <p class='emptyState-message'>{message}</p>
   {@render children?.()}
</div>

<style lang='scss'>
   .emptyState {
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: var(--space-2);
      padding: var(--space-5) var(--space-4);
      border: 1px dashed var(--color-border-strong);
      border-radius: var(--radius-md);
      color: var(--color-text-muted);
      text-align: center;

      &-message {
         max-width: 36ch;
      }
   }
</style>
