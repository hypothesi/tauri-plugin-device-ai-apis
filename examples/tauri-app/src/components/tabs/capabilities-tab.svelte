<script>
   import CircleCheck from '@lucide/svelte/icons/circle-check';
   import CircleMinus from '@lucide/svelte/icons/circle-minus';
   import RefreshCw from '@lucide/svelte/icons/refresh-cw';

   import Button from '../ui/button.svelte';
   import InlineError from '../ui/inline-error.svelte';
   import Page from '../ui/page.svelte';
   import Panel from '../ui/panel.svelte';
   import StatusBadge from '../ui/status-badge.svelte';
   import { device, loadCapabilities } from '../../lib/capabilities.svelte.js';
   import { features, navItems } from '../../lib/demo-config.js';

   /** @type {{ onNavigate: (tabID: string) => void }} */
   let { onNavigate } = $props();

   const groups = navItems
      .map((item) => {
         return {
            tab: item.id,
            label: item.label,
            features: features.filter((feature) => {
               return feature.tab === item.id;
            }),
         };
      })
      .filter((group) => {
         return group.features.length > 0;
      });

   const availableCount = $derived(
      features.filter((feature) => {
         return device.capabilities?.[feature.key]?.available;
      }).length,
   );

   const webFallbacks = $derived([
      { label: 'Web Speech recognition', isAvailable: device.platform.hasWebSpeechRecognition },
      { label: 'Web Speech synthesis', isAvailable: device.platform.hasWebSpeechSynthesis },
      { label: 'BarcodeDetector', isAvailable: device.platform.hasBarcodeDetection },
   ]);

   /** @param {string[]} languages */
   function summarizeLanguages(languages) {
      return languages.length === 1 ? '1 language' : `${languages.length} languages`;
   }
</script>

<Page
   title='Capabilities'
   description='What the plugin reports for this device. Each feature links to the tab that demonstrates it.'
>
   {#snippet actions()}
      <Button
         icon={RefreshCw}
         label='Refresh'
         pendingLabel='Refreshing'
         isPending={device.isLoading}
         onclick={loadCapabilities}
      />
   {/snippet}

   <Panel title='This device' api='getCapabilities' class='capabilities-summary'>
      {#if device.error}
         <InlineError error={device.error} />
      {:else}
         <dl class='capabilities-facts'>
            <div class='capabilities-fact'>
               <dt>Features available</dt>
               <dd class='capabilities-count' data-testid='capability-count'>
                  {#if device.capabilities}
                     <span class='capabilities-countValue'>{availableCount}</span>
                     <span class='capabilities-countTotal'>of {features.length}</span>
                  {:else}
                     <span class='capabilities-countTotal'>Loading</span>
                  {/if}
               </dd>
            </div>
            <div class='capabilities-fact'>
               <dt>Runtime</dt>
               <dd>{device.platform.isTauri ? 'Tauri, native plugin commands' : 'Browser, web API fallbacks only'}</dd>
            </div>
            {#if !device.platform.isTauri}
               <div class='capabilities-fact'>
                  <dt>Web APIs</dt>
                  <dd class='capabilities-webApis'>
                     {#each webFallbacks as fallback (fallback.label)}
                        <StatusBadge
                           tone={fallback.isAvailable ? 'success' : 'neutral'}
                           label={fallback.label}
                        />
                     {/each}
                  </dd>
               </div>
            {/if}
         </dl>
      {/if}
   </Panel>

   {#each groups as group (group.tab)}
      <Panel title={group.label}>
         {#snippet actions()}
            <Button
               size='sm'
               variant='ghost'
               label='Open'
               aria-label={`Open the ${group.label} tab`}
               onclick={() => {
                  onNavigate(group.tab);
               }}
            />
         {/snippet}

         <ul class='capabilities-list'>
            {#each group.features as feature (feature.key)}
               {@const status = device.capabilities?.[feature.key]}
               <li class='capabilities-item' data-feature={feature.key} data-available={status?.available ?? 'unknown'}>
                  <feature.icon class='icon capabilities-itemIcon' aria-hidden='true' />
                  <div class='capabilities-itemText'>
                     <span class='capabilities-itemLabel'>{feature.label}</span>
                     <code class='capabilities-itemKey'>{feature.key}</code>
                  </div>
                  <div class='capabilities-itemTags'>
                     {#if status?.available}
                        {#if !status.onDevice}
                           <StatusBadge tone='warning' label='Cloud' />
                        {/if}
                        {#if status.requiresPermission}
                           <StatusBadge tone='info' label='Needs permission' />
                        {/if}
                        {#if status.supportedLanguages?.length}
                           <StatusBadge label={summarizeLanguages(status.supportedLanguages)} />
                        {/if}
                     {/if}
                     {#if status}
                        <StatusBadge
                           tone={status.available ? 'success' : 'neutral'}
                           icon={status.available ? CircleCheck : CircleMinus}
                           label={status.available ? 'Available' : 'Unavailable'}
                        />
                     {/if}
                  </div>
               </li>
            {/each}
         </ul>
      </Panel>
   {/each}
</Page>

<style lang='scss'>
   .capabilities {
      &-facts {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-4) var(--space-7);
         margin: 0;
      }

      &-fact {
         display: flex;
         flex-direction: column;
         gap: var(--space-1);

         dt {
            color: var(--color-text-muted);
            font-size: var(--font-size-sm);
         }

         dd {
            margin: 0;
            font-weight: var(--font-weight-medium);
         }
      }

      &-count {
         display: flex;
         align-items: baseline;
         gap: var(--space-1);
      }

      &-countValue {
         font-size: var(--font-size-2xl);
         font-weight: var(--font-weight-semibold);
         font-variant-numeric: tabular-nums;
         line-height: 1;
      }

      &-countTotal {
         color: var(--color-text-muted);
         font-size: var(--font-size-lg);
         font-weight: var(--font-weight-regular);
      }

      &-webApis {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-1);
      }

      &-list {
         display: flex;
         flex-direction: column;
         padding: 0;
         margin: calc(var(--space-2) * -1) 0;
         list-style: none;
      }

      &-item {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-2) var(--space-3);
         min-height: calc(var(--size-control) + var(--space-2));
         padding: var(--space-2) 0;

         & + & {
            border-top: 1px solid var(--color-border);
         }

         &[data-available='false'] {
            color: var(--color-text-muted);
         }

         :global(.capabilities-itemIcon) {
            color: var(--color-text-muted);
         }
      }

      &-itemText {
         display: flex;
         flex: 1 1 8rem;
         flex-direction: column;
         min-width: 0;
      }

      &-itemLabel {
         font-weight: var(--font-weight-medium);
      }

      &-itemKey {
         color: var(--color-text-muted);
         font-size: var(--font-size-xs);
      }

      // Badges stay right-aligned on the label's line and wrap among themselves first;
      // the whole group drops below the label only when the row is too narrow.
      &-itemTags {
         display: flex;
         flex: 0 1 auto;
         flex-wrap: wrap;
         justify-content: flex-end;
         gap: var(--space-1);
         margin-inline-start: auto;
      }
   }

   :global(.capabilities-summary) {
      grid-column: 1 / -1;
   }
</style>
