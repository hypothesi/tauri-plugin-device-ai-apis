<script>
   import PageHeader from './page-header.svelte';

   /**
    * @type {{
    *    title: string,
    *    description: string,
    *    featureKeys?: readonly string[],
    *    layout?: 'columns' | 'stack',
    *    actions?: import('svelte').Snippet,
    *    children: import('svelte').Snippet,
    * }}
    */
   let { title, description, featureKeys = [], layout = 'columns', actions, children } = $props();
</script>

<div class='page'>
   <PageHeader {title} {description} {featureKeys} {actions} />
   <div class={['page-content', `page-content--${layout}`]}>
      {@render children()}
   </div>
</div>

<style lang='scss'>
   .page {
      display: flex;
      flex-direction: column;
      gap: var(--space-5);
      width: 100%;
      max-width: var(--size-content-max);
      margin-inline: auto;

      &-content {
         display: grid;
         align-items: start;
         gap: var(--space-4);

         &--columns {
            grid-template-columns: repeat(auto-fit, minmax(min(100%, var(--size-column-min)), 1fr));
         }

         &--stack {
            grid-template-columns: minmax(0, 1fr);
         }
      }
   }
</style>
