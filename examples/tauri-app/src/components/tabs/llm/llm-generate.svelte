<script>
   import { llm } from '@hypothesi/tauri-plugin-device-ai-apis';
   import Sparkles from '@lucide/svelte/icons/sparkles';
   import Waves from '@lucide/svelte/icons/waves';
   import X from '@lucide/svelte/icons/x';

   import LlmResponse from './llm-response.svelte';
   import Button from '../../ui/button.svelte';
   import CheckboxField from '../../ui/checkbox-field.svelte';
   import Disclosure from '../../ui/disclosure.svelte';
   import EmptyState from '../../ui/empty-state.svelte';
   import FilePicker from '../../ui/file-picker.svelte';
   import InlineError from '../../ui/inline-error.svelte';
   import Panel from '../../ui/panel.svelte';
   import RangeField from '../../ui/range-field.svelte';
   import SelectField from '../../ui/select-field.svelte';
   import TextField from '../../ui/text-field.svelte';
   import { llmExamples, llmTools } from '../../../lib/demo-config.js';
   import { blobToBase64, fetchSample } from '../../../lib/files.js';
   import { Operation } from '../../../lib/Operation.svelte.js';

   const SAMPLE_IMAGE = 'ocr_text.png',
         TOOL_SYSTEM_PROMPT =
            'You have access to on-device tools. Call only the tools the request needs, and use the exact values they return.';

   const useCases = Object.freeze([
      { value: 'general', label: 'General' },
      { value: 'contentTagging', label: 'Content tagging' },
   ]);

   /** @type {{ unavailable?: string }} */
   let { unavailable = '' } = $props();

   const generate = new Operation('llm.generate'),
         stream = new Operation('llm.generateStream');

   let prompt = $state('Explain in one paragraph why on-device models are useful for privacy.'),
       systemPrompt = $state(''),
       temperature = $state(0.7),
       maxTokens = $state(512),
       useCase = $state('general'),
       /** @type {Record<string, boolean>} */
       enabledTools = $state({}),
       /** @type {{ name: string, base64: string } | null} */
       image = $state(null),
       /** @type {'generate' | 'stream' | null} */
       lastMode = $state(null);

   const streamed = $state({
      content: '',
      /** @type {import('@hypothesi/tauri-plugin-device-ai-apis').LlmToolCall[]} */
      toolCalls: [],
      /** @type {string | null} */
      finishReason: null,
      /** @type {import('@hypothesi/tauri-plugin-device-ai-apis').LlmUsage | null} */
      usage: null,
   });

   const selectedTools = $derived(
            llmTools.filter((tool) => {
               return enabledTools[tool.type];
            }),
         ),
         needsImage = $derived(
            selectedTools.some((tool) => {
               return tool.usesImage;
            }),
         ),
         isBusy = $derived(generate.isPending || stream.isPending),
         isReady = $derived(Boolean(prompt.trim()) && (!needsImage || image !== null) && !unavailable),
         toolSummary = $derived(
            selectedTools.length
               ? `Tools: ${selectedTools
                    .map((tool) => {
                       return tool.label;
                    })
                    .join(', ')}`
               : 'Tools',
         );

   $effect(() => {
      // An image is only sent to the OCR and barcode tools, so drop it when neither is
      // selected rather than sending something the user can no longer see.
      if (!needsImage && image) {
         image = null;
      }
   });

   /** @param {number} value */
   function formatTemperature(value) {
      return value.toFixed(1);
   }

   /** @param {typeof llmExamples[number]} example */
   function applyExample(example) {
      prompt = example.prompt;
      enabledTools = Object.fromEntries(
         example.tools.map((type) => {
            return [ type, true ];
         }),
      );
   }

   /**
    * @param {Blob} blob
    * @param {string} name
    */
   async function attach(blob, name) {
      image = { name, base64: await blobToBase64(blob) };
   }

   async function attachSample() {
      await attach(await fetchSample(SAMPLE_IMAGE), SAMPLE_IMAGE);
   }

   /** @returns {import('@hypothesi/tauri-plugin-device-ai-apis').LlmGenerateOptions} */
   function buildOptions() {
      const tools = selectedTools.map((tool) => {
               return { type: tool.type };
            }),
            system = systemPrompt.trim() || (tools.length ? TOOL_SYSTEM_PROMPT : '');

      return {
         prompt,
         temperature,
         maxTokens,
         ...(system ? { systemPrompt: system } : {}),
         ...(useCase === 'general' ? {} : { useCase }),
         ...(tools.length ? { tools, toolChoice: 'auto' } : {}),
         ...(needsImage && image ? { images: [ { base64: image.base64 } ] } : {}),
      };
   }

   function runGenerate() {
      lastMode = 'generate';
      generate.run(
         () => {
            return llm.generate(buildOptions());
         },
         {
            summarize: (result) => {
               return `${result.content.length} characters (${result.finishReason})`;
            },
         },
      );
   }

   function runStream() {
      const options = buildOptions();

      lastMode = 'stream';
      streamed.content = '';
      streamed.toolCalls = [];
      streamed.finishReason = null;
      streamed.usage = null;

      stream.run(
         async () => {
            /** @type {string | null} */
            let streamError = null;

            await llm.generateStream(options, (event) => {
               if (event.type === 'delta') {
                  streamed.content += event.content;
               } else if (event.type === 'toolCall') {
                  streamed.toolCalls = [ ...streamed.toolCalls, event.toolCall ];
               } else if (event.type === 'done') {
                  streamed.content = event.content;
                  streamed.finishReason = event.finishReason;
                  streamed.usage = event.usage ?? null;
               } else {
                  streamError = event.message;
               }
            });

            if (streamError) {
               throw new Error(streamError);
            }

            return { ...streamed };
         },
         {
            summarize: (result) => {
               return `${result.content.length} characters streamed`;
            },
         },
      );
   }
</script>

<Panel title='Generate' api='llm.generateStream' {unavailable}>
   <TextField label='Prompt' bind:value={prompt} multiline rows={3} disabled={isBusy || Boolean(unavailable)} />

   <div class='llmGenerate-examples' role='group' aria-label='Example prompts'>
      {#each llmExamples as example (example.label)}
         <Button
            size='sm'
            variant='ghost'
            label={example.label}
            disabled={isBusy || Boolean(unavailable)}
            onclick={() => {
               applyExample(example);
            }}
         />
      {/each}
   </div>

   <Disclosure summary={toolSummary}>
      <fieldset class='llmGenerate-tools' disabled={isBusy}>
         <legend class='sr-only'>Tools</legend>
         <p class='llmGenerate-hint'>An attached image reaches the model only through OCR and Barcode.</p>
         <div class='llmGenerate-toolGrid'>
            {#each llmTools as tool (tool.type)}
               <CheckboxField label={tool.label} bind:checked={enabledTools[tool.type]} />
            {/each}
         </div>
      </fieldset>
   </Disclosure>

   <Disclosure summary='Generation options'>
      <TextField
         label='System prompt'
         bind:value={systemPrompt}
         placeholder={selectedTools.length ? TOOL_SYSTEM_PROMPT : 'You are a concise technical writer.'}
         disabled={isBusy}
      />
      <RangeField label='Temperature' bind:value={temperature} min={0} max={2} step={0.1} format={formatTemperature} disabled={isBusy} />
      <RangeField label='Max tokens' bind:value={maxTokens} min={64} max={4096} step={64} disabled={isBusy} />
      <SelectField label='Use case' bind:value={useCase} options={useCases} disabled={isBusy} />
   </Disclosure>

   {#if needsImage}
      <div class='llmGenerate-image'>
         {#if image}
            <span class='llmGenerate-imageName'>Image <code>{image.name}</code></span>
            <Button
               size='sm'
               variant='ghost'
               icon={X}
               label='Remove'
               onclick={() => {
                  image = null;
               }}
            />
         {:else}
            <span class='llmGenerate-imageName llmGenerate-imageName--missing'>OCR and Barcode need an image.</span>
            <FilePicker
               label='Attach'
               onSelect={(file) => {
                  attach(file, file.name);
               }}
            />
            <Button size='sm' variant='ghost' label='Use sample' onclick={attachSample} />
         {/if}
      </div>
   {/if}

   <div class='llmGenerate-actions'>
      <Button
         variant='primary'
         icon={Waves}
         label='Stream'
         pendingLabel='Streaming'
         isPending={stream.isPending}
         disabled={!isReady || generate.isPending}
         data-action='llm-stream'
         onclick={runStream}
      />
      <Button
         icon={Sparkles}
         label='Generate'
         pendingLabel='Generating'
         isPending={generate.isPending}
         disabled={!isReady || stream.isPending}
         data-action='llm-generate'
         onclick={runGenerate}
      />
   </div>

   {#if lastMode === 'stream'}
      {#if streamed.content || streamed.toolCalls.length || stream.isPending}
         <LlmResponse
            content={streamed.content}
            toolCalls={streamed.toolCalls}
            finishReason={streamed.finishReason}
            usage={streamed.usage}
            durationMs={stream.durationMs}
            isStreaming={stream.isPending}
            raw={stream.result ?? undefined}
         />
      {/if}
      {#if stream.error}
         <InlineError error={stream.error} />
      {/if}
   {:else if lastMode === 'generate' && generate.result}
      <LlmResponse
         content={generate.result.content}
         toolCalls={generate.result.toolCalls}
         finishReason={generate.result.finishReason}
         usage={generate.result.usage}
         durationMs={generate.durationMs}
         raw={generate.result}
      />
   {:else if lastMode === 'generate' && generate.error}
      <InlineError error={generate.error} />
   {:else if lastMode === 'generate' && generate.isPending}
      <EmptyState message='llm.generate() returns once the whole answer is ready.' />
   {:else if !unavailable}
      <EmptyState message='Stream shows tokens as they arrive; Generate waits for the full answer.' />
   {/if}
</Panel>

<style lang='scss'>
   .llmGenerate {
      &-examples,
      &-actions {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-2);
      }

      &-examples {
         gap: var(--space-1);
         margin-top: calc(var(--space-2) * -1);
      }

      &-tools {
         display: flex;
         flex-direction: column;
         gap: var(--space-3);
         min-width: 0;
         padding: 0;
         margin: 0;
         border: 0;
      }

      &-hint {
         color: var(--color-text-faint);
         font-size: var(--font-size-sm);
      }

      &-toolGrid {
         display: grid;
         grid-template-columns: repeat(auto-fill, minmax(9rem, 1fr));
         gap: var(--space-2) var(--space-3);
      }

      &-image {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-2);
      }

      &-imageName {
         flex: 1 1 12rem;

         &--missing {
            color: var(--color-warning);
         }
      }
   }
</style>
