<script>
   import Field from './field.svelte';

   /**
    * @type {{
    *    label: string,
    *    value: string,
    *    hint?: string,
    *    multiline?: boolean,
    *    rows?: number,
    *    placeholder?: string,
    *    disabled?: boolean,
    *    monospace?: boolean,
    *    onkeydown?: (event: KeyboardEvent) => void,
    * }}
    */
   let {
      label,
      value = $bindable(),
      hint = '',
      multiline = false,
      rows = 3,
      placeholder = '',
      disabled = false,
      monospace = false,
      onkeydown,
   } = $props();
</script>

<Field {label} {hint}>
   {#snippet children({ id, hintID })}
      {#if multiline}
         <textarea
            {id}
            class={['textField', { 'textField--mono': monospace }]}
            aria-describedby={hintID}
            bind:value
            {rows}
            {placeholder}
            {disabled}
            {onkeydown}
         ></textarea>
      {:else}
         <input
            {id}
            type='text'
            class={['textField', { 'textField--mono': monospace }]}
            aria-describedby={hintID}
            bind:value
            {placeholder}
            {disabled}
            {onkeydown}
         />
      {/if}
   {/snippet}
</Field>

<style lang='scss'>
   .textField {
      @include control-surface;

      width: 100%;
      min-height: var(--size-control);
      padding: var(--space-1) var(--space-2);

      &::placeholder {
         color: var(--color-text-muted);
      }

      &:disabled {
         background: var(--color-surface-sunken);
         color: var(--color-text-muted);
      }

      &--mono {
         font-family: var(--font-family-mono);
         font-size: var(--font-size-sm);

         @media (pointer: coarse) {
            font-size: var(--font-size-control);
         }
      }
   }

   textarea.textField {
      padding: var(--space-2);
      line-height: var(--line-height-prose);
      resize: vertical;
   }
</style>
