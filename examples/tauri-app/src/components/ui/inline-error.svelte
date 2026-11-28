<script>
   import CircleAlert from '@lucide/svelte/icons/circle-alert';

   /** @type {{ error: import('../../lib/errors.js').DescribedError }} */
   let { error } = $props();
</script>

<div class='inlineError' role='alert'>
   <CircleAlert class='icon inlineError-icon' aria-hidden='true' />
   <div class='inlineError-body'>
      <p class='inlineError-title'>
         {error.title}
         <code class='inlineError-code'>{error.code}</code>
      </p>
      <p class='inlineError-message'>{error.message}</p>
      {#if error.hint}
         <p class='inlineError-hint'>{error.hint}</p>
      {/if}
   </div>
</div>

<style lang='scss'>
   .inlineError {
      display: flex;
      gap: var(--space-2);
      padding: var(--space-3);
      border: 1px solid var(--color-danger);
      border-radius: var(--radius-md);
      background: var(--color-danger-subtle);

      :global(.inlineError-icon) {
         margin-top: 0.0625rem;
         color: var(--color-danger);
      }

      &-body {
         display: flex;
         flex-direction: column;
         gap: var(--space-1);
         min-width: 0;
      }

      &-title {
         display: flex;
         flex-wrap: wrap;
         align-items: baseline;
         gap: var(--space-2);
         color: var(--color-danger);
         font-weight: var(--font-weight-semibold);
      }

      &-code {
         font-size: var(--font-size-xs);
         font-weight: var(--font-weight-regular);
      }

      &-message {
         overflow-wrap: anywhere;
      }

      &-hint {
         color: var(--color-text-muted);
      }
   }
</style>
