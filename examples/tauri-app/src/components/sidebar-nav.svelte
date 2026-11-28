<script>
   import { activityLog } from '../lib/activity-log.svelte.js';
   import { device } from '../lib/capabilities.svelte.js';
   import { navItems } from '../lib/demo-config.js';
   import { createSlidingIndicator } from '../lib/motion.js';
   import { status } from '../lib/status.svelte.js';

   /** @type {{ activeTab: string, onNavigate: (tabID: string) => void }} */
   let { activeTab, onNavigate } = $props();

   const currentTask = $derived(status.tasks[status.tasks.length - 1]),
         extraTaskCount = $derived(Math.max(status.tasks.length - 1, 0)),
         [ send, receive ] = createSlidingIndicator();

   /** @type {HTMLElement | undefined} */
   let nav = $state();

   // On a phone the sections are one row that scrolls sideways. A tab opened from a link
   // elsewhere on the page can be outside that row's visible part, so bring it into view.
   $effect(() => {
      nav?.querySelector(`[data-nav="${activeTab}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
   });
</script>

<aside class='sidebar'>
   <div class='sidebar-inner'>
      <div class='sidebar-brand'>
         <p class='sidebar-brandName'>Device AI Demo</p>
         <p class='sidebar-brandPackage'>tauri-plugin-device-ai-apis</p>
      </div>

      <nav bind:this={nav} class='sidebar-nav' aria-label='Demo sections'>
         {#each navItems as item (item.id)}
            <button
               type='button'
               class={['sidebar-navItem', `area--${item.area}`, { 'sidebar-navItem--active': activeTab === item.id }]}
               aria-current={activeTab === item.id ? 'page' : undefined}
               data-nav={item.id}
               onclick={() => {
                  onNavigate(item.id);
               }}
            >
               {#if activeTab === item.id}
                  <span class='sidebar-navIndicator' in:receive={{ key: 'active' }} out:send={{ key: 'active' }}></span>
               {/if}
               <item.icon aria-hidden='true' />
               <span class='sidebar-navLabel'>{item.label}</span>
               {#if item.id === 'activity' && activityLog.entries.length}
                  {#key activityLog.entries.length}
                     <span class='sidebar-navCount'>
                        {activityLog.entries.length}<span class='sr-only'> entries</span>
                     </span>
                  {/key}
               {/if}
            </button>
         {/each}
      </nav>

      <div class='sidebar-footer'>
         <p class='sidebar-status' role='status' data-status={currentTask ? 'busy' : 'idle'}>
            <span class='sidebar-light' aria-hidden='true'></span>
            {#if currentTask}
               <span class='sidebar-statusText'>
                  <code>{currentTask.label}</code>
                  {#if extraTaskCount}
                     <span>+{extraTaskCount} more</span>
                  {/if}
               </span>
            {:else}
               <span class='sidebar-statusText'>Idle</span>
            {/if}
         </p>
         <p class='sidebar-runtime'>
            {device.platform.isTauri ? 'Native plugin' : 'Browser preview'}
         </p>
      </div>
   </div>

   <p class='sr-only' aria-live='polite'>{status.announcement}</p>
</aside>

<style lang='scss'>
   .sidebar {
      container: sidebar / inline-size;
      flex: 1 1 var(--size-sidebar);
      border-inline-end: 1px solid var(--color-border);
      border-block-end: 1px solid var(--color-border);
      background: var(--color-surface);

      &-inner {
         position: sticky;
         top: 0;
         display: flex;
         flex-direction: column;
         gap: var(--space-4);
         max-height: 100dvh;
         padding: var(--space-4) var(--space-3);
      }

      &-brand {
         display: flex;
         flex-direction: column;
         gap: 0.125rem;
         padding-inline: var(--space-2);
      }

      &-brandName {
         font-size: var(--font-size-lg);
         font-weight: var(--font-weight-bold);
         letter-spacing: var(--tracking-tight);
      }

      &-brandPackage {
         overflow: hidden;
         color: var(--color-text-faint);
         text-overflow: ellipsis;
         white-space: nowrap;
         font-family: var(--font-family-mono);
         font-size: var(--font-size-xs);
      }

      &-nav {
         display: flex;
         flex-wrap: wrap;
         gap: 0.125rem;
      }

      // `isolation` lets the indicator sit behind the label without going behind the
      // sidebar itself.
      &-navItem {
         position: relative;
         isolation: isolate;
         display: flex;
         flex: 1 1 9rem;
         align-items: center;
         gap: var(--space-2);
         min-height: var(--size-control);
         padding: 0 var(--space-2);
         border: 0;
         border-radius: var(--radius-md);
         background: transparent;
         color: var(--color-text-muted);
         font-weight: var(--font-weight-medium);
         text-align: start;
         cursor: pointer;
         transition:
            background-color var(--duration-fast) var(--easing-standard),
            color var(--duration-fast) var(--easing-standard),
            transform var(--duration-fast) var(--easing-standard);
         user-select: none;

         @include press;

         :global(.icon) {
            color: var(--area-strong);
         }

         @include hover {
            background: var(--color-surface-hover);
            color: var(--color-text);
         }

         &--active {
            color: var(--color-text);
            font-weight: var(--font-weight-semibold);

            @include hover {
               background: transparent;
            }
         }
      }

      &-navIndicator {
         position: absolute;
         z-index: -1;
         inset: 0;
         border-radius: inherit;
         background: var(--area-subtle);
      }

      &-navLabel {
         flex: 1;
      }

      &-navCount {
         padding: 0 var(--space-2);
         border-radius: var(--radius-pill);
         background: var(--color-neutral-subtle);
         color: var(--color-text-muted);
         font-size: var(--font-size-xs);
         font-variant-numeric: tabular-nums;

         @include pop;
      }

      &-footer {
         display: flex;
         flex-direction: column;
         gap: var(--space-1);
         padding: var(--space-3) var(--space-2) 0;
         margin-top: auto;
         border-top: 1px solid var(--color-border);
         font-size: var(--font-size-sm);
      }

      &-status {
         display: flex;
         align-items: center;
         gap: var(--space-2);

         &[data-status='busy'] {
            color: var(--color-text);
         }
      }

      // The status "signal light": steady green when idle, pulsing while a call runs.
      &-light {
         flex: none;
         width: 0.5rem;
         height: 0.5rem;
         border-radius: var(--radius-pill);
         background: var(--color-success);
         box-shadow: 0 0 0 3px var(--color-success-subtle);

         [data-status='busy'] > & {
            background: var(--color-warning);
            box-shadow: 0 0 0 3px var(--color-warning-subtle);
            animation: pulse var(--duration-signal) ease-in-out infinite;

            @media (prefers-reduced-motion: reduce) {
               animation: none;
            }
         }
      }

      &-statusText {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-1);
         min-width: 0;
         overflow-wrap: anywhere;
      }

      &-runtime {
         color: var(--color-text-muted);
      }
   }

   @keyframes pulse {
      50% {
         opacity: 0.35;
      }
   }

   // When the main column wraps below, the sidebar spans the whole width. It then becomes a
   // compact bar: the brand and status on one line, and the sections in one row that
   // scrolls sideways, so every tab keeps most of a phone screen for its content.
   @container sidebar (min-width: 18rem) {
      .sidebar {
         &-inner {
            flex-flow: row wrap;
            align-items: center;
            gap: var(--space-2);
            padding-block: var(--space-2);
         }

         &-brand {
            flex: 1 1 auto;
         }

         &-brandPackage,
         &-runtime {
            display: none;
         }

         &-footer {
            flex: 0 1 auto;
            min-width: 0;
            padding: 0 var(--space-2);
            margin-top: 0;
            border-top: 0;
         }

         &-status {
            min-width: 0;
         }

         &-statusText {
            display: block;
            overflow: hidden;
            white-space: nowrap;
            text-overflow: ellipsis;
         }

         // Last, so the brand and the status share the first line. The status is not
         // focusable, so the tab order is unchanged. `position: relative` keeps the
         // screen-reader count inside the scrolling row. Without it the count's absolute
         // box widens the page, and the Android WebView zooms the whole page out to fit.
         &-nav {
            position: relative;
            flex: 1 1 100%;
            flex-wrap: nowrap;
            order: 1;
            overflow-x: auto;
            scrollbar-width: none;
            overscroll-behavior-x: contain;
         }

         &-navItem {
            flex: none;
         }
      }
   }
</style>
