<script>
   import Field from './field.svelte';

   /**
    * @typedef {{ value: string, label: string }} Option
    * @type {{
    *    label: string,
    *    value: string,
    *    options?: readonly Option[],
    *    groups?: readonly { label: string, options: readonly Option[] }[],
    *    hint?: string,
    *    disabled?: boolean,
    *    onchange?: (event: Event) => void,
    * }}
    */
   let { label, value = $bindable(), options = [], groups = [], hint = '', disabled = false, onchange } = $props();
</script>

<Field {label} {hint}>
   {#snippet children({ id, hintID })}
      <select {id} class='selectField' aria-describedby={hintID} bind:value {disabled} {onchange}>
         {#each options as option (option.value)}
            <option value={option.value}>{option.label}</option>
         {/each}
         {#each groups as group (group.label)}
            <optgroup label={group.label}>
               {#each group.options as option (option.value)}
                  <option value={option.value}>{option.label}</option>
               {/each}
            </optgroup>
         {/each}
      </select>
   {/snippet}
</Field>

<style lang='scss'>
   .selectField {
      @include control-surface;

      width: 100%;
      // WebKit ignores min-height on a native select, so the height is set outright.
      height: var(--size-control);
      padding: 0 var(--space-2);

      &:disabled {
         color: var(--color-text-muted);
      }
   }
</style>
