<script>
   import Field from './field.svelte';

   /**
    * @type {{
    *    label: string,
    *    value: number,
    *    min: number,
    *    max: number,
    *    step?: number,
    *    format?: (value: number) => string,
    *    hint?: string,
    *    disabled?: boolean,
    * }}
    */
   let {
      label,
      value = $bindable(),
      min,
      max,
      step = 1,
      format = String,
      hint = '',
      disabled = false,
   } = $props();
</script>

<Field {label} {hint} aside={format(value)}>
   {#snippet children({ id, hintID })}
      <input
         {id}
         class='rangeField'
         type='range'
         aria-describedby={hintID}
         aria-valuetext={format(value)}
         bind:value
         {min}
         {max}
         {step}
         {disabled}
      />
   {/snippet}
</Field>

<style lang='scss'>
   .rangeField {
      width: 100%;
      margin: 0;
      accent-color: var(--color-accent);
   }
</style>
