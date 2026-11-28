<script>
   import ArrowRight from '@lucide/svelte/icons/arrow-right';
   import LayoutGrid from '@lucide/svelte/icons/layout-grid';
   import RefreshCw from '@lucide/svelte/icons/refresh-cw';

   import Button from '../ui/button.svelte';
   import InlineError from '../ui/inline-error.svelte';
   import Page from '../ui/page.svelte';
   import SegmentMeter from '../ui/segment-meter.svelte';
   import { device, loadCapabilities } from '../../lib/capabilities.svelte.js';
   import { features, getNavItem, navItems } from '../../lib/demo-config.js';

   /** @type {{ onNavigate: (tabID: string) => void }} */
   let { onNavigate } = $props();

   const groups = navItems
      .map((item) => {
         return {
            tab: item.id,
            label: item.label,
            area: item.area,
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
         ),
         segments = $derived(
            features.map((feature) => {
               return {
                  key: feature.key,
                  tone: device.capabilities?.[feature.key]?.available ? 'on' : 'off',
                  area: getNavItem(feature.tab)?.area,
               };
            }),
         );

   /**
    * One muted line of qualifiers instead of a pill for each.
    *
    * @param {import('@hypothesi/tauri-plugin-device-ai-apis').FeatureStatus | undefined} status
    */
   function describeQualifiers(status) {
      if (!status) {
         return '';
      }

      // "Unavailable" already says it; the preview banner explains the browser case once.
      if (!status.available) {
         return '';
      }

      const languages = status.supportedLanguages?.length;

      return [
         status.onDevice ? 'On device' : 'Cloud',
         status.requiresPermission && 'needs permission',
         languages && `${languages} ${languages === 1 ? 'language' : 'languages'}`,
      ]
         .filter(Boolean)
         .join(' · ');
   }
</script>

<Page title='Capabilities' description='What getCapabilities() reports for this device.' icon={LayoutGrid}>
   {#snippet figure()}
      {#if device.capabilities}
         <div class='capabilities-figure' data-testid='capability-count'>
            <span class='capabilities-figureValue'>
               {availableCount}
               <span class='capabilities-figureTotal'>of {features.length} available</span>
            </span>
            <SegmentMeter {segments} label={`${availableCount} of ${features.length} features available`} />
         </div>
      {/if}
   {/snippet}
   {#snippet actions()}
      <Button
         variant='ghost'
         icon={RefreshCw}
         ariaLabel='Refresh capabilities'
         title='Refresh'
         isPending={device.isLoading}
         onclick={loadCapabilities}
      />
   {/snippet}

   {#if device.error}
      <InlineError error={device.error} />
   {/if}

   {#each groups as group (group.tab)}
      <section class={['capabilities-group', `area--${group.area}`]} aria-labelledby={`capabilities-${group.tab}`}>
         <button
            type='button'
            class='capabilities-groupTitle'
            id={`capabilities-${group.tab}`}
            onclick={() => {
               onNavigate(group.tab);
            }}
         >
            {group.label}
            <ArrowRight size={14} aria-hidden='true' />
            <span class='sr-only'>, open tab</span>
         </button>

         <ul class='capabilities-list'>
            {#each group.features as feature (feature.key)}
               {@const status = device.capabilities?.[feature.key]}
               <li class='capabilities-item' data-feature={feature.key} data-available={status?.available ?? 'unknown'}>
                  <feature.icon class='icon capabilities-itemIcon' aria-hidden='true' />
                  <div class='capabilities-itemText'>
                     <span class='capabilities-itemLabel'>{feature.label}</span>
                     {#if describeQualifiers(status)}
                        <span class='capabilities-itemQualifiers'>{describeQualifiers(status)}</span>
                     {/if}
                  </div>
                  <span class='capabilities-itemStatus'>
                     <span class='capabilities-dot' aria-hidden='true'></span>
                     {status ? (status.available ? 'Available' : 'Unavailable') : '...'}
                  </span>
               </li>
            {/each}
         </ul>
      </section>
   {/each}
</Page>

<style lang='scss'>
   .capabilities {
      &-figure {
         display: flex;
         flex-direction: column;
         align-items: flex-end;
         gap: var(--space-2);
      }

      &-figureValue {
         display: flex;
         align-items: baseline;
         gap: var(--space-2);
         font-size: var(--font-size-3xl);
         font-weight: var(--font-weight-bold);
         font-variant-numeric: tabular-nums;
         letter-spacing: var(--tracking-tight);
         line-height: 1;
      }

      &-figureTotal {
         color: var(--color-text-faint);
         font-size: var(--font-size-lg);
         font-weight: var(--font-weight-medium);
         letter-spacing: 0;
      }

      &-group {
         display: flex;
         flex-direction: column;
         gap: var(--space-2);
         min-width: 0;
         padding: var(--space-4) var(--space-5) var(--space-3);
         border: 1px solid var(--color-border);
         border-top: 2px solid var(--area-solid);
         border-radius: var(--radius-lg);
         background: var(--color-surface);
         box-shadow: var(--shadow-1);

         @include enter-staggered;
      }

      &-groupTitle {
         display: inline-flex;
         align-items: center;
         align-self: flex-start;
         gap: var(--space-2);
         padding: 0;
         border: 0;
         background: none;
         color: var(--color-text);
         font-size: var(--font-size-lg);
         font-weight: var(--font-weight-semibold);
         cursor: pointer;
         transition: color var(--duration-fast) var(--easing-standard);

         :global(.icon) {
            color: var(--color-text-faint);
            transition:
               color var(--duration-fast) var(--easing-standard),
               transform var(--duration-fast) var(--easing-standard);
         }

         @include hover {
            color: var(--area-strong);

            :global(.icon) {
               color: var(--area-strong);
               transform: translateX(2px);
            }
         }
      }

      &-list {
         display: flex;
         flex-direction: column;
         padding: 0;
         margin: 0;
         list-style: none;
      }

      &-item {
         display: flex;
         align-items: center;
         gap: var(--space-3);
         padding: var(--space-3) 0;

         & + & {
            border-top: 1px solid var(--color-border);
         }

         :global(.capabilities-itemIcon) {
            color: var(--area-strong);
         }

         &[data-available='false'] {
            :global(.capabilities-itemIcon),
            .capabilities-itemLabel {
               color: var(--color-text-faint);
            }
         }
      }

      &-itemText {
         display: flex;
         flex: 1;
         flex-direction: column;
         gap: 0.125rem;
         min-width: 0;
      }

      &-itemLabel {
         font-weight: var(--font-weight-medium);
      }

      &-itemQualifiers {
         color: var(--color-text-faint);
         font-size: var(--font-size-sm);
      }

      &-itemStatus {
         display: inline-flex;
         flex: none;
         align-items: center;
         gap: var(--space-2);
         color: var(--color-text-muted);
         font-size: var(--font-size-sm);
         transition: color var(--duration-normal) var(--easing-standard);

         [data-available='true'] > & {
            color: var(--color-success);
         }
      }

      &-dot {
         width: 0.4375rem;
         height: 0.4375rem;
         border-radius: var(--radius-pill);
         background: var(--color-border-strong);
         transition: background-color var(--duration-normal) var(--easing-standard);

         [data-available='true'] & {
            background: var(--color-success);
         }
      }
   }
</style>
