<script>
   import { llm } from '@hypothesi/tauri-plugin-device-ai-apis';
   import Cpu from '@lucide/svelte/icons/cpu';
   import RefreshCw from '@lucide/svelte/icons/refresh-cw';
   import { onMount } from 'svelte';

   import LlmChat from './llm/llm-chat.svelte';
   import LlmGenerate from './llm/llm-generate.svelte';
   import LlmStructured from './llm/llm-structured.svelte';
   import LlmWriting from './llm/llm-writing.svelte';
   import Button from '../ui/button.svelte';
   import InlineError from '../ui/inline-error.svelte';
   import Page from '../ui/page.svelte';
   import Disclosure from '../ui/disclosure.svelte';
   import SegmentedTabs from '../ui/segmented-tabs.svelte';
   import { device, getUnavailableReason } from '../../lib/capabilities.svelte.js';
   import { llmCapabilityLabels } from '../../lib/demo-config.js';
   import { Operation } from '../../lib/Operation.svelte.js';

   const sections = Object.freeze([
      { id: 'generate', label: 'Generate', component: LlmGenerate },
      { id: 'structured', label: 'Structured', component: LlmStructured },
      { id: 'chat', label: 'Chat', component: LlmChat },
      { id: 'writing', label: 'Writing', component: LlmWriting },
   ]);

   const availability = new Operation('llm.checkAvailability'),
         modelInfo = new Operation('llm.getModelInfo');

   let section = $state('generate');

   const model = $derived(modelInfo.result),
         unavailable = $derived.by(() => {
            if (availability.result && !availability.result.available) {
               return availability.result.reason ? `Model unavailable: ${availability.result.reason}` : 'Model unavailable';
            }

            return getUnavailableReason('languageModel');
         }),
         statusLabel = $derived.by(() => {
            if (unavailable) {
               return unavailable;
            }

            return availability.result ? 'Ready' : 'Checking';
         }),
         isChecking = $derived(availability.isPending || modelInfo.isPending),
         supportedCapabilities = $derived(
            llmCapabilityLabels.filter((capability) => {
               return model?.capabilities[capability.key];
            }),
         ),
         unsupportedCapabilities = $derived(
            llmCapabilityLabels.filter((capability) => {
               return model && !model.capabilities[capability.key];
            }),
         );

   /** @param {{ label: string }} item */
   function getLabel(item) {
      return item.label;
   }

   async function check() {
      if (!device.platform.isTauri) {
         return;
      }

      modelInfo.reset();

      const result = await availability.run(
         () => {
            return llm.checkAvailability();
         },
         {
            summarize: (status) => {
               return status.available ? 'available' : `unavailable (${status.reason ?? 'no reason'})`;
            },
         },
      );

      if (result?.available) {
         await modelInfo.run(
            () => {
               return llm.getModelInfo();
            },
            {
               summarize: (info) => {
                  return `${info.name} (${info.provider})`;
               },
            },
         );
      }
   }

   onMount(() => {
      check();
   });
</script>

<Page
   title='Language model'
   description='Apple Foundation Models on macOS 26 and iOS 26.'
   icon={Cpu}
   layout='stack'
>
   <div class='llm-model' aria-busy={isChecking || undefined}>
      <p class='llm-summary'>
         <span class={['llm-light', { 'llm-light--ready': availability.result?.available && !unavailable }]} aria-hidden='true'></span>
         <span class='llm-status' data-testid='llm-status'>{statusLabel}</span>
         {#if model}
            <span class='llm-modelName'>{model.name}</span>
            <span class='llm-facts'>
               {model.onDevice ? 'on device' : 'hosted'} · {model.contextWindow.toLocaleString()}-token context
            </span>
         {/if}
         <code class='llm-api'>llm.getModelInfo()</code>
         {#if device.platform.isTauri}
            <Button size='sm' variant='ghost' icon={RefreshCw} ariaLabel='Check availability again' title='Check again' isPending={isChecking} onclick={check} />
         {/if}
      </p>

      {#if availability.error}
         <InlineError error={availability.error} />
      {:else if modelInfo.error}
         <InlineError error={modelInfo.error} />
      {/if}

      {#if model}
         <Disclosure summary='Model details'>
            <dl class='llm-details'>
               <dt>Provider</dt>
               <dd><code>{model.provider}</code></dd>
               <dt>Supports</dt>
               <dd>{supportedCapabilities.map(getLabel).join(', ')}</dd>
               {#if unsupportedCapabilities.length}
                  <dt>Does not support</dt>
                  <dd>{unsupportedCapabilities.map(getLabel).join(', ')}</dd>
               {/if}
            </dl>
         </Disclosure>
      {/if}
   </div>

   <SegmentedTabs items={sections} bind:value={section} idPrefix='llm' label='Language model API' />

   {#each sections as item (item.id)}
      <div id={`llm-panel-${item.id}`} role='tabpanel' aria-labelledby={`llm-tab-${item.id}`} hidden={section !== item.id}>
         <item.component {unavailable} />
      </div>
   {/each}
</Page>

<style lang='scss'>
   .llm {
      &-model {
         display: flex;
         flex-direction: column;
         gap: var(--space-2);
         padding: var(--space-3) var(--space-4);
         border: 1px solid var(--color-border);
         border-radius: var(--radius-lg);
         background: var(--color-surface);

         @include enter;
      }

      &-summary {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-1) var(--space-3);
      }

      &-light {
         width: 0.5rem;
         height: 0.5rem;
         border-radius: var(--radius-pill);
         background: var(--color-border-strong);
         transition:
            background-color var(--duration-normal) var(--easing-standard),
            box-shadow var(--duration-normal) var(--easing-standard);

         &--ready {
            background: var(--color-success);
            box-shadow: 0 0 0 3px var(--color-success-subtle);
         }
      }

      &-status {
         font-weight: var(--font-weight-semibold);
      }

      &-modelName {
         font-weight: var(--font-weight-medium);
      }

      &-facts {
         color: var(--color-text-muted);
      }

      &-api {
         margin-inline-start: auto;
         color: var(--color-text-faint);
         font-size: var(--font-size-xs);
      }

      &-details {
         display: grid;
         grid-template-columns: max-content 1fr;
         gap: var(--space-1) var(--space-4);
         margin: 0;
         font-size: var(--font-size-sm);

         dt {
            color: var(--color-text-faint);
         }

         dd {
            margin: 0;
         }
      }
   }
</style>
