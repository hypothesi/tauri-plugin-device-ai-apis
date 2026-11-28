<script>
   import Upload from '@lucide/svelte/icons/upload';

   import Button from './button.svelte';

   /**
    * A real button opens the native file dialog, so the picker is reachable and
    * operable from the keyboard like any other control.
    *
    * @type {{
    *    label: string,
    *    accept?: string,
    *    disabled?: boolean,
    *    onSelect: (file: File) => void,
    *    [key: string]: unknown,
    * }}
    */
   let { label, accept = 'image/*', disabled = false, onSelect, ...rest } = $props();

   /** @type {HTMLInputElement | undefined} */
   let input = $state();

   function openDialog() {
      input?.click();
   }

   /** @param {Event & { currentTarget: HTMLInputElement }} event */
   function handleChange(event) {
      const [file] = event.currentTarget.files ?? [];

      // Clear the value so choosing the same file again still fires `change`.
      event.currentTarget.value = '';

      if (file) {
         onSelect(file);
      }
   }
</script>

<Button {...rest} {label} icon={Upload} {disabled} onclick={openDialog} />
<input bind:this={input} type='file' {accept} hidden tabindex='-1' onchange={handleChange} />
