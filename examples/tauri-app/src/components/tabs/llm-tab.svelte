<script>
   import { llm } from '@hypothesi/tauri-plugin-device-ai-apis';
   import RefreshCw from '@lucide/svelte/icons/refresh-cw';
   import { onMount } from 'svelte';

   import LlmChat from './llm/llm-chat.svelte';
   import LlmGenerate from './llm/llm-generate.svelte';
   import LlmStructured from './llm/llm-structured.svelte';
   import LlmWriting from './llm/llm-writing.svelte';
   import Button from '../ui/button.svelte';
   import InlineError from '../ui/inline-error.svelte';
   import Page from '../ui/page.svelte';
   import Panel from '../ui/panel.svelte';
   import SegmentedTabs from '../ui/segmented-tabs.svelte';
   import StatusBadge from '../ui/status-badge.svelte';
   import { listFeatureKeys, llmCapabilityLabels } from '../../lib/demo-config.js';
   import { Operation } from '../../lib/Operation.svelte.js';

   const sections = Object.freeze([
      { id: 'generate', label: 'Generate', component: LlmGenerate },
      { id: 'structured', label: 'Structured output', component: LlmStructured },
      { id: 'chat', label: 'Chat session', component: LlmChat },
      { id: 'writing', label: 'Summarize and rewrite', component: LlmWriting },
   ]);

   const availability = new Operation('llm.checkAvailability'),
         modelInfo = new Operation('llm.getModelInfo');

   let section = $state('generate');

   const model = $derived(modelInfo.result),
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
   description='Prompt Apple Foundation Models, the on-device model of macOS 26 and iOS 26 with Apple Intelligence. Other platforms report it as unavailable.'
   featureKeys={listFeatureKeys('llm')}
   layout='stack'
>
   <Panel title='Model' api={[ 'llm.checkAvailability', 'llm.getModelInfo' ]}>
      {#snippet actions()}
         <Button size='sm' variant='ghost' icon={RefreshCw} label='Check again' isPending={isChecking} onclick={check} />
      {/snippet}

      {#if availability.error}
         <InlineError error={availability.error} />
      {:else if modelInfo.error}
         <InlineError error={modelInfo.error} />
      {:else}
         <dl class='llm-facts' aria-busy={isChecking || undefined}>
            <div class='llm-fact'>
               <dt>Status</dt>
               <dd data-testid='llm-status'>
                  {#if availability.result}
                     <StatusBadge
                        tone={availability.result.available ? 'success' : 'danger'}
                        label={availability.result.available ? 'Ready' : 'Unavailable'}
                     />
                  {:else}
                     <StatusBadge label='Checking' />
                  {/if}
               </dd>
            </div>
            {#if availability.result && !availability.result.available && availability.result.reason}
               <div class='llm-fact'>
                  <dt>Reason</dt>
                  <dd>{availability.result.reason}</dd>
               </div>
            {/if}
            {#if model}
               <div class='llm-fact'>
                  <dt>Model</dt>
                  <dd>{model.name}</dd>
               </div>
               <div class='llm-fact'>
                  <dt>Provider</dt>
                  <dd><code class='llm-identifier'>{model.provider}</code></dd>
               </div>
               <div class='llm-fact'>
                  <dt>Context window</dt>
                  <dd>{model.contextWindow.toLocaleString()} tokens</dd>
               </div>
               <div class='llm-fact'>
                  <dt>Runs</dt>
                  <dd>{model.onDevice ? 'On device' : 'Hosted'}</dd>
               </div>
            {/if}
         </dl>
         {#if model}
            <ul class='llm-capabilities' aria-label='Supported capabilities'>
               {#each supportedCapabilities as capability (capability.key)}
                  <li><StatusBadge tone='success' label={capability.label} /></li>
               {/each}
            </ul>
            {#if unsupportedCapabilities.length}
               <p class='llm-unsupported'>
                  Not supported: {unsupportedCapabilities.map(getLabel).join(', ')}
               </p>
            {/if}
         {/if}
      {/if}
   </Panel>

   <SegmentedTabs items={sections} bind:value={section} idPrefix='llm' label='Language model API' />

   {#each sections as item (item.id)}
      <div id={`llm-panel-${item.id}`} role='tabpanel' aria-labelledby={`llm-tab-${item.id}`} hidden={section !== item.id}>
         <item.component />
      </div>
   {/each}
</Page>

<style lang='scss'>
   .llm {
      &-facts {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-3) var(--space-6);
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

      &-identifier {
         font-size: var(--font-size-sm);
         font-weight: var(--font-weight-regular);
      }

      &-unsupported {
         color: var(--color-text-muted);
         font-size: var(--font-size-sm);
      }

      &-capabilities {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-1);
         padding: 0;
         margin: 0;
         list-style: none;
      }
   }
</style>
