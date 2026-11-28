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
   import { getUnavailableReason } from '../../lib/capabilities.svelte.js';
   import { listFeatureKeys, sampleLanguageTexts, translationLanguages } from '../../lib/demo-config.js';
   import { formatDuration, formatPercent, getLanguageName } from '../../lib/format.js';
   import { Operation } from '../../lib/Operation.svelte.js';

   const AVAILABILITY_BADGES = Object.freeze({
      installed: { tone: 'success', label: 'Model installed' },
      supported: { tone: 'warning', label: 'Model download needed' },
      unsupported: { tone: 'danger', label: 'Pair not supported' },
   });

   const identify = new Operation('text.identifyLanguage'),
         availability = new Operation('text.checkTranslationAvailability'),
         translate = new Operation('text.translate');

   let identifyInput = $state(sampleLanguageTexts[1].value),
       translateInput = $state('Hello! The model running this translation never leaves your device.'),
       from = $state('en'),
       to = $state('es');

   // Alternatives below one percent are noise next to the detected language.
   const MIN_ALTERNATIVE_CONFIDENCE = 0.01;

   const identifyUnavailable = $derived(getUnavailableReason('languageIdentification')),
         translateUnavailable = $derived(getUnavailableReason('translation')),
         isSamePair = $derived(from === to),
         pairStatus = $derived(availability.result?.status),
         badge = $derived(pairStatus ? AVAILABILITY_BADGES[pairStatus] : null);

   $effect(() => {
      const source = from,
            target = to;

      if (source === target || translateUnavailable) {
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

   /** @param {import('@hypothesi/tauri-plugin-device-ai-apis').LanguageIdentification} result */
   function listAlternatives(result) {
      return (result.alternatives ?? []).filter((item) => {
         return item.confidence >= MIN_ALTERNATIVE_CONFIDENCE;
      });
   }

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
   description='Language identification and on-device translation.'
   icon={Languages}
   featureKeys={listFeatureKeys('text')}
>
   <Panel title='Identify language' api='text.identifyLanguage' unavailable={identifyUnavailable}>
      <TextField label='Text' bind:value={identifyInput} multiline rows={3} disabled={identify.isPending || Boolean(identifyUnavailable)} />

      <div class='text-samples' role='group' aria-label='Sample text'>
         {#each sampleLanguageTexts as sample (sample.label)}
            <Button
               size='sm'
               variant='ghost'
               label={sample.label}
               disabled={identify.isPending || Boolean(identifyUnavailable)}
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
            disabled={!identifyInput.trim() || Boolean(identifyUnavailable)}
            data-action='identify-language'
            onclick={runIdentify}
         />
      </div>

      {#if !identifyUnavailable}
         <OperationOutput operation={identify} emptyMessage='Pick a sample or type any text.'>
            {#snippet children(result)}
               {@const alternatives = listAlternatives(result)}
               <ResultBlock
                  title='Detected language'
                  meta={[ identify.durationMs !== null && formatDuration(identify.durationMs) ]}
                  raw={result}
                  data-testid='language-result'
               >
                  <p class='text-language'>
                     {getLanguageName(result.language)}
                     <code class='text-code'>{result.language}</code>
                  </p>
                  <Meter label='Confidence' value={result.confidence} />
                  {#each alternatives as alternative (alternative.language)}
                     <Meter label={getLanguageName(alternative.language)} value={alternative.confidence} />
                  {/each}
               </ResultBlock>
            {/snippet}
         </OperationOutput>
      {/if}
   </Panel>

   <Panel title='Translate' api='text.translate' unavailable={translateUnavailable}>
      <TextField label='Text' bind:value={translateInput} multiline rows={3} disabled={translate.isPending || Boolean(translateUnavailable)} />

      <div class='text-pair'>
         <SelectField label='From' bind:value={from} options={translationLanguages} disabled={translate.isPending || Boolean(translateUnavailable)} />
         <Button
            variant='ghost'
            icon={ArrowLeftRight}
            ariaLabel='Swap languages'
            disabled={translate.isPending || Boolean(translateUnavailable)}
            onclick={swap}
         />
         <SelectField label='To' bind:value={to} options={translationLanguages} disabled={translate.isPending || Boolean(translateUnavailable)} />
      </div>

      <div class='text-actions'>
         <Button
            variant='primary'
            icon={Play}
            label='Translate'
            pendingLabel='Translating'
            isPending={translate.isPending}
            disabled={!translateInput.trim() || isSamePair || pairStatus === 'unsupported' || Boolean(translateUnavailable)}
            data-action='translate'
            onclick={runTranslate}
         />
         {#if !translateUnavailable}
            <span class='text-availability' aria-live='polite'>
               {#if isSamePair}
                  <StatusBadge tone='neutral' label='Choose two languages' />
               {:else if availability.isPending}
                  <StatusBadge tone='neutral' label='Checking' />
               {:else if availability.error}
                  <StatusBadge tone='warning' label='Availability unknown' title={availability.error.message} />
               {:else if badge}
                  <StatusBadge tone={badge.tone} label={badge.label} data-testid='translation-availability' />
               {/if}
            </span>
         {/if}
      </div>

      {#if !translateUnavailable}
         <OperationOutput operation={translate} emptyMessage='checkTranslationAvailability() runs whenever the pair changes.'>
            {#snippet children(result)}
               <ResultBlock
                  title={`${getLanguageName(result.sourceLanguage)} to ${getLanguageName(result.targetLanguage)}`}
                  meta={[ translate.durationMs !== null && formatDuration(translate.durationMs) ]}
                  copyText={result.translatedText}
                  raw={result}
                  data-testid='translation-result'
               >
                  <p class='text-output'>{result.translatedText}</p>
               </ResultBlock>
            {/snippet}
         </OperationOutput>
      {/if}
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
         gap: var(--space-3);
         font-size: var(--font-size-2xl);
         font-weight: var(--font-weight-semibold);
         letter-spacing: var(--tracking-tight);
      }

      &-code {
         color: var(--area-strong);
         font-size: var(--font-size-md);
         font-weight: var(--font-weight-regular);
         letter-spacing: 0;
      }

      &-pair {
         display: grid;
         grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
         align-items: end;
         gap: var(--space-2);
      }

      &-actions {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-2) var(--space-3);
      }

      &-output {
         font-size: var(--font-size-xl);
         font-weight: var(--font-weight-medium);
         letter-spacing: -0.01em;
         line-height: var(--line-height-prose);
      }
   }
</style>
