<script>
   /** @type {{ message: string }} */
   let { message } = $props();
</script>

<p class='emptyState'>{message}</p>

<style lang='scss'>
   .emptyState {
      color: var(--color-text-faint);
   }
</style>
