<script>
   import { setLucideProps } from '@lucide/svelte/context';
   import { onMount, tick } from 'svelte';

   import Info from '@lucide/svelte/icons/info';

   import SidebarNav from './components/sidebar-nav.svelte';
   import ActivityTab from './components/tabs/activity-tab.svelte';
   import CapabilitiesTab from './components/tabs/capabilities-tab.svelte';
   import LlmTab from './components/tabs/llm-tab.svelte';
   import SpeechTab from './components/tabs/speech-tab.svelte';
   import TestsTab from './components/tabs/tests-tab.svelte';
   import TextTab from './components/tabs/text-tab.svelte';
   import VisionTab from './components/tabs/vision-tab.svelte';
   import { device, loadCapabilities } from './lib/capabilities.svelte.js';
   import { navItems } from './lib/demo-config.js';

   const ICON_SIZE = 16,
         ICON_STROKE = 1.75;

   const tabs = Object.freeze({
      capabilities: CapabilitiesTab,
      speech: SpeechTab,
      vision: VisionTab,
      text: TextTab,
      llm: LlmTab,
      tests: TestsTab,
      activity: ActivityTab,
   });

   setLucideProps({ size: ICON_SIZE, strokeWidth: ICON_STROKE, class: 'icon' });

   let activeTab = $state('capabilities');

   /** @param {string} tabID */
   async function navigate(tabID) {
      activeTab = tabID;
      await tick();
      // Move focus to the new page so keyboard and screen-reader users land on its content.
      document.querySelector(`[data-tab='${tabID}'] h1`)?.focus();
   }

   onMount(() => {
      loadCapabilities();
   });
</script>

<div class='app'>
   <SidebarNav {activeTab} onNavigate={navigate} />

   <main class='app-main'>
      {#if !device.platform.isTauri}
         <p class='app-preview' data-testid='preview-banner'>
            <Info size={14} aria-hidden='true' />
            Browser preview. Native features need the app.
         </p>
      {/if}
      <!-- Every tab stays mounted so its inputs, results and open sessions survive navigation. -->
      {#each navItems as item (item.id)}
         {@const Tab = tabs[item.id]}
         <div class={['app-tab', `area--${item.area}`]} data-tab={item.id} hidden={activeTab !== item.id}>
            <Tab onNavigate={navigate} />
         </div>
      {/each}
   </main>
</div>

<style lang='scss'>
   // The main column, not the container, fills the window. On a phone the sidebar wraps
   // above it, and a container height would be shared between both rows, stretching the
   // navigation bar on short tabs.
   .app {
      display: flex;
      flex-wrap: wrap;
      align-content: flex-start;

      &-main {
         flex: 999 1 30rem;
         min-width: 0;
         min-height: 100dvh;
         padding: var(--space-6) var(--space-5) var(--space-8);
      }

      &-preview {
         display: flex;
         align-items: center;
         gap: var(--space-2);
         max-width: var(--size-content-max);
         padding: var(--space-2) var(--space-3);
         margin: calc(var(--space-2) * -1) auto var(--space-5);
         border: 1px solid var(--color-border);
         border-radius: var(--radius-md);
         background: var(--color-surface);
         color: var(--color-text-muted);
         font-size: var(--font-size-sm);
         animation: fade-in var(--duration-enter) var(--easing-standard) backwards;
      }
   }
</style>
