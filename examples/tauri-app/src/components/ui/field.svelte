<script>
   /**
    * Label, control and hint laid out the same way for every form control.
    *
    * @type {{
    *    label: string,
    *    hint?: string,
    *    aside?: string,
    *    children: import('svelte').Snippet<[{ id: string, hintID: string | undefined }]>,
    * }}
    */
   let { label, hint = '', aside = '', children } = $props();

   const id = $props.id(),
         hintID = $derived(hint ? `${id}-hint` : undefined);
</script>

<div class='field'>
   <div class='field-labelRow'>
      <label class='field-label' for={id}>{label}</label>
      {#if aside}
         <span class='field-aside'>{aside}</span>
      {/if}
   </div>

   {@render children({ id, hintID })}

   {#if hint}
      <p class='field-hint' id={hintID}>{hint}</p>
   {/if}
</div>

<style lang='scss'>
   .field {
      display: flex;
      flex-direction: column;
      gap: var(--space-1);
      min-width: 0;

      &-labelRow {
         display: flex;
         align-items: baseline;
         justify-content: space-between;
         gap: var(--space-2);
      }

      &-label {
         font-weight: var(--font-weight-medium);
      }

      &-aside {
         color: var(--color-text-muted);
         font-size: var(--font-size-sm);
         font-variant-numeric: tabular-nums;
      }

      &-hint {
         color: var(--color-text-muted);
         font-size: var(--font-size-sm);
      }
   }
</style>
