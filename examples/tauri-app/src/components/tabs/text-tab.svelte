<script>
   import { text } from '@hypothesi/tauri-plugin-device-ai-apis';
   import ArrowLeftRight from '@lucide/svelte/icons/arrow-left-right';
   import Languages from '@lucide/svelte/icons/languages';
   import Play from '@lucide/svelte/icons/play';
   import { untrack } from 'svelte';

   import Button from '../ui/button.svelte';
   import Meter from '../ui/meter.svelte';
   import OperationOutput from '../ui/operation-output.svelte';
   import Page from '../ui/page.svelte';
   import Panel from '../ui/panel.svelte';
   import ResultBlock from '../ui/result-block.svelte';
   import SelectField from '../ui/select-field.svelte';
   import StatusBadge from '../ui/status-badge.svelte';
   import TextField from '../ui/text-field.svelte';
   import { listFeatureKeys, sampleLanguageTexts, translationLanguages } from '../../lib/demo-config.js';
   import { formatDuration, formatPercent, getLanguageName } from '../../lib/format.js';
   import { Operation } from '../../lib/Operation.svelte.js';

   const AVAILABILITY_BADGES = Object.freeze({
      installed: { tone: 'success', label: 'Model installed' },
      supported: { tone: 'warning', label: 'Supported, model download needed' },
      unsupported: { tone: 'danger', label: 'Pair not supported' },
   });

   const identify = new Operation('text.identifyLanguage'),
         availability = new Operation('text.checkTranslationAvailability'),
         translate = new Operation('text.translate');

   let identifyInput = $state(sampleLanguageTexts[1].value),
       translateInput = $state('Hello! The model running this translation never leaves your device.'),
       from = $state('en'),
       to = $state('es');

   const isSamePair = $derived(from === to),
         pairStatus = $derived(availability.result?.status),
         badge = $derived(pairStatus ? AVAILABILITY_BADGES[pairStatus] : null);

   $effect(() => {
      const source = from,
            target = to;

      if (source === target) {
         return;
      }

      untrack(() => {
         availability.run(
            () => {
               return text.checkTranslationAvailability(source, target);
            },
            {
               summarize: (result) => {
                  return `${source} -> ${target} ${result.status}`;
               },
            },
         );
      });
   });

   function runIdentify() {
      identify.run(
         () => {
            return text.identifyLanguage(identifyInput);
         },
         {
            summarize: (result) => {
               return `${result.language} (${formatPercent(result.confidence)})`;
            },
         },
      );
   }

   function runTranslate() {
      translate.run(
         () => {
            return text.translate(translateInput, from, to);
         },
         {
            summarize: (result) => {
               return `${result.translatedText.length} characters`;
            },
         },
      );
   }

   function swap() {
      [ from, to ] = [ to, from ];
   }
</script>

<Page
   title='Text'
   description='Identify the language of a passage and translate it with on-device models.'
   featureKeys={listFeatureKeys('text')}
>
   <Panel title='Language identification' api='text.identifyLanguage'>
      <TextField label='Text' bind:value={identifyInput} multiline rows={4} disabled={identify.isPending} />

      <div class='text-samples' role='group' aria-label='Sample text'>
         {#each sampleLanguageTexts as sample (sample.label)}
            <Button
               size='sm'
               label={sample.label}
               disabled={identify.isPending}
               aria-pressed={identifyInput === sample.value}
               onclick={() => {
                  identifyInput = sample.value;
               }}
            />
         {/each}
      </div>

      <div>
         <Button
            variant='primary'
            icon={Play}
            label='Identify'
            pendingLabel='Identifying'
            isPending={identify.isPending}
            disabled={!identifyInput.trim()}
            data-action='identify-language'
            onclick={runIdentify}
         />
      </div>

      <OperationOutput operation={identify} emptyIcon={Languages} emptyMessage='Pick a sample or type any text, then identify it.'>
         {#snippet children(result)}
            <ResultBlock
               title='Detected language'
               meta={[ identify.durationMs !== null && formatDuration(identify.durationMs) ]}
               raw={result}
               data-testid='language-result'
            >
               <p class='text-language'>
                  <strong>{getLanguageName(result.language)}</strong>
                  <code>{result.language}</code>
               </p>
               <Meter label='Confidence' value={result.confidence} />
               {#if result.alternatives?.length}
                  <p class='text-subheading'>Alternatives</p>
                  {#each result.alternatives as alternative (alternative.language)}
                     <Meter label={`${getLanguageName(alternative.language)} (${alternative.language})`} value={alternative.confidence} />
                  {/each}
               {/if}
            </ResultBlock>
         {/snippet}
      </OperationOutput>
   </Panel>

   <Panel title='Translation' api={[ 'text.checkTranslationAvailability', 'text.translate' ]}>
      <TextField label='Text' bind:value={translateInput} multiline rows={4} disabled={translate.isPending} />

      <div class='text-pair'>
         <SelectField label='From' bind:value={from} options={translationLanguages} disabled={translate.isPending} />
         <Button
            variant='ghost'
            icon={ArrowLeftRight}
            ariaLabel='Swap languages'
            disabled={translate.isPending}
            onclick={swap}
         />
         <SelectField label='To' bind:value={to} options={translationLanguages} disabled={translate.isPending} />
      </div>

      <p class='text-availability' aria-live='polite'>
         {#if isSamePair}
            <StatusBadge tone='neutral' label='Choose two different languages' />
         {:else if availability.isPending}
            <StatusBadge tone='neutral' label='Checking availability' />
         {:else if availability.error}
            <StatusBadge tone='warning' label='Availability unknown' title={availability.error.message} />
         {:else if badge}
            <StatusBadge tone={badge.tone} label={badge.label} data-testid='translation-availability' />
         {/if}
      </p>

      <div>
         <Button
            variant='primary'
            icon={Play}
            label='Translate'
            pendingLabel='Translating'
            isPending={translate.isPending}
            disabled={!translateInput.trim() || isSamePair || pairStatus === 'unsupported'}
            data-action='translate'
            onclick={runTranslate}
         />
      </div>

      <OperationOutput operation={translate} emptyIcon={ArrowLeftRight} emptyMessage='The translation appears here.'>
         {#snippet children(result)}
            <ResultBlock
               title='Translation'
               meta={[ `${result.sourceLanguage} -> ${result.targetLanguage}`, translate.durationMs !== null && formatDuration(translate.durationMs) ]}
               copyText={result.translatedText}
               raw={result}
               data-testid='translation-result'
            >
               <p class='text-output'>{result.translatedText}</p>
            </ResultBlock>
         {/snippet}
      </OperationOutput>
   </Panel>
</Page>

<style lang='scss'>
   .text {
      &-samples {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-1);
      }

      &-language {
         display: flex;
         align-items: baseline;
         gap: var(--space-2);
         font-size: var(--font-size-xl);

         code {
            color: var(--color-text-muted);
            font-size: var(--font-size-md);
         }
      }

      &-subheading {
         color: var(--color-text-muted);
         font-size: var(--font-size-sm);
         font-weight: var(--font-weight-medium);
      }

      &-pair {
         display: grid;
         grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
         align-items: end;
         gap: var(--space-2);
      }

      &-availability {
         min-height: 1.25rem;
      }

      &-output {
         font-size: var(--font-size-lg);
         line-height: var(--line-height-prose);
      }
   }
</style>
