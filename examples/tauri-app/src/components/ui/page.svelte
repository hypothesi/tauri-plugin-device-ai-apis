<script>
   import PageHeader from './page-header.svelte';

   /**
    * @type {{
    *    title: string,
    *    description: string,
    *    icon?: import('svelte').Component<any>,
    *    featureKeys?: readonly string[],
    *    layout?: 'columns' | 'stack',
    *    actions?: import('svelte').Snippet,
    *    figure?: import('svelte').Snippet,
    *    children: import('svelte').Snippet,
    * }}
    */
   let { title, description, icon, featureKeys = [], layout = 'columns', actions, figure, children } = $props();
</script>

<div class='page'>
   <PageHeader {title} {description} {icon} {featureKeys} {actions} {figure} />
   <div class={['page-content', `page-content--${layout}`]}>
      {@render children()}
   </div>
</div>

<style lang='scss'>
   .page {
      display: flex;
      flex-direction: column;
      gap: var(--space-6);
      width: 100%;
      max-width: var(--size-content-max);
      margin-inline: auto;

      // Read by the entrance of everything in the content, so it follows the header.
      &-content {
         --enter-delay: var(--duration-stagger);

         display: grid;
         align-items: start;
         gap: var(--space-5);

         &--columns {
            grid-template-columns: repeat(auto-fit, minmax(min(100%, var(--size-column-min)), 1fr));
         }

         &--stack {
            grid-template-columns: minmax(0, 1fr);
         }
      }
   }
</style>
