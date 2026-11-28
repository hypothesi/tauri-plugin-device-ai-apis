<script>
   import CircleAlert from '@lucide/svelte/icons/circle-alert';

   /** @type {{ error: import('../../lib/errors.js').DescribedError }} */
   let { error } = $props();
</script>

<div class='inlineError' role='alert'>
   <p class='inlineError-title'>
      <CircleAlert class='icon inlineError-icon' aria-hidden='true' />
      <span>{error.title}</span>
      <code class='inlineError-code'>{error.code}</code>
   </p>
   {#if error.detail}
      <p class='inlineError-detail'>{error.detail}</p>
   {/if}
   {#if error.action}
      <p class='inlineError-action'>{error.action}</p>
   {/if}
</div>

<style lang='scss'>
   .inlineError {
      display: flex;
      flex-direction: column;
      gap: var(--space-1);
      padding: var(--space-3) var(--space-3) var(--space-3) var(--space-4);
      border-inline-start: 2px solid var(--color-danger);
      border-start-end-radius: var(--radius-md);
      border-end-end-radius: var(--radius-md);
      background: var(--color-danger-subtle);

      @include enter;

      &-title {
         display: flex;
         align-items: center;
         gap: var(--space-2);
         color: var(--color-danger);
         font-weight: var(--font-weight-semibold);

         :global(.inlineError-icon) {
            margin-inline-start: calc(var(--space-1) * -1);
         }
      }

      &-code {
         margin-inline-start: auto;
         color: var(--color-text-muted);
         font-size: var(--font-size-xs);
         font-weight: var(--font-weight-regular);
         overflow-wrap: anywhere;
      }

      &-detail {
         color: var(--color-text-muted);
         overflow-wrap: anywhere;
      }
   }
</style>
