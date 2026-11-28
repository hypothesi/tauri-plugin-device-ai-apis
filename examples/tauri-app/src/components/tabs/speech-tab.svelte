<script>
   import { speech } from '@hypothesi/tauri-plugin-device-ai-apis';
   import AudioLines from '@lucide/svelte/icons/audio-lines';
   import Mic from '@lucide/svelte/icons/mic';
   import Play from '@lucide/svelte/icons/play';
   import Radio from '@lucide/svelte/icons/radio';
   import Square from '@lucide/svelte/icons/square';
   import { onDestroy, onMount } from 'svelte';

   import Button from '../ui/button.svelte';
   import Disclosure from '../ui/disclosure.svelte';
   import InlineError from '../ui/inline-error.svelte';
   import OperationOutput from '../ui/operation-output.svelte';
   import Page from '../ui/page.svelte';
   import Panel from '../ui/panel.svelte';
   import RangeField from '../ui/range-field.svelte';
   import ResultBlock from '../ui/result-block.svelte';
   import SelectField from '../ui/select-field.svelte';
   import Signal from '../ui/signal.svelte';
   import TextField from '../ui/text-field.svelte';
   import { log } from '../../lib/activity-log.svelte.js';
   import { getUnavailableReason } from '../../lib/capabilities.svelte.js';
   import { listFeatureKeys, recognitionLanguages } from '../../lib/demo-config.js';
   import { describeError } from '../../lib/errors.js';
   import { formatDuration, formatPercent } from '../../lib/format.js';
   import { Operation } from '../../lib/Operation.svelte.js';
   import { announce, beginTask } from '../../lib/status.svelte.js';

   /** @typedef {import('@hypothesi/tauri-plugin-device-ai-apis').RecognitionResult} RecognitionResult */

   const recognizeOnce = new Operation('speech.recognize'),
         stopSession = new Operation('speech.stopRecognition'),
         voices = new Operation('speech.getVoices'),
         synthesize = new Operation('speech.synthesize');

   let language = $state('en-US'),
       /** @type {'oneShot' | 'session' | null} */
       lastSource = $state(null);

   const session = $state({
      /** @type {'idle' | 'starting' | 'listening' | 'stopping'} */
      phase: 'idle',
      /** @type {string | null} */
      id: null,
      transcript: '',
      isFinal: false,
      // The session's last event can arrive before `startRecognition` resolves.
      hasEnded: false,
      /** @type {import('../../lib/errors.js').DescribedError | null} */
      error: null,
   });

   let ttsText = $state('On-device speech synthesis, rendered by the operating system.'),
       voiceID = $state(''),
       rate = $state(1),
       pitch = $state(1),
       volume = $state(1),
       spokenText = $state('');

   /** @type {(() => void) | null} */
   let endListeningTask = null;

   const recognitionUnavailable = $derived(getUnavailableReason('speechRecognition')),
         synthesisUnavailable = $derived(getUnavailableReason('speechSynthesis')),
         isSessionActive = $derived(session.phase !== 'idle'),
         lastResult = $derived(lastSource === 'session' ? stopSession : recognizeOnce),
         voiceGroups = $derived(groupVoicesByLanguage(voices.result ?? []));

   /** @param {import('@hypothesi/tauri-plugin-device-ai-apis').Voice[]} list */
   function groupVoicesByLanguage(list) {
      /** @type {Map<string, typeof list>} */
      const byLanguage = list.reduce((memo, voice) => {
         return memo.set(voice.language, [ ...(memo.get(voice.language) ?? []), voice ]);
      }, new Map());

      return [ ...byLanguage.entries() ]
         .sort(([ a ], [ b ]) => {
            return a.localeCompare(b);
         })
         .map(([ code, items ]) => {
            return {
               label: code,
               options: items.map((voice) => {
                  return { value: voice.id, label: voice.isDefault ? `${voice.name} (default)` : voice.name };
               }),
            };
         });
   }

   /** @param {RecognitionResult} result */
   function summarizeTranscript(result) {
      return result.text ? `"${result.text}"` : 'no text';
   }

   function listenOnce() {
      lastSource = 'oneShot';
      recognizeOnce.run(
         () => {
            return speech.recognize({ language });
         },
         { summarize: summarizeTranscript },
      );
   }

   /** @param {import('@hypothesi/tauri-plugin-device-ai-apis').SpeechTranscriptEvent} event */
   function handleTranscript(event) {
      if (session.phase !== 'starting' && session.phase !== 'listening') {
         return;
      }

      if (event.text) {
         session.transcript = event.text;
         session.isFinal = event.isFinal;
      }

      if (event.sessionEnded) {
         session.hasEnded = true;
         log(`speech.startRecognition(): session ${event.sessionId} ended by itself`, 'info');
         collectSession();
      }
   }

   async function startSession() {
      // The phase changes before the first await, so a second click cannot open a
      // second native session that nothing could stop.
      if (session.phase !== 'idle' || recognizeOnce.isPending) {
         return;
      }

      session.phase = 'starting';
      session.error = null;
      session.transcript = '';
      session.isFinal = false;
      session.hasEnded = false;
      lastSource = 'session';
      stopSession.reset();
      endListeningTask = beginTask('speech.startRecognition() - microphone open');

      try {
         session.id = await speech.startRecognition(
            { language, continuous: true, interimResults: true },
            handleTranscript,
         );
         session.phase = 'listening';
         log(`speech.startRecognition(): session ${session.id} started`, 'success');
         if (session.hasEnded) {
            collectSession();
         } else {
            announce('Listening. Live transcript updates below.');
         }
      } catch (error) {
         session.error = describeError(error);
         session.phase = 'idle';
         log(`speech.startRecognition(): ${session.error.title}. ${session.error.message}`, 'error');
         endListeningTask?.();
         endListeningTask = null;
      }
   }

   /**
    * Stops the session, or collects the outcome of one that ended by itself. Only the first
    * call does anything, so the Stop button and the session's last event cannot both
    * collect it.
    */
   async function collectSession() {
      if (session.phase !== 'listening' || !session.id) {
         return;
      }

      const id = session.id;

      session.phase = 'stopping';
      await stopSession.run(
         () => {
            return speech.stopRecognition(id);
         },
         { summarize: summarizeTranscript },
      );
      session.phase = 'idle';
      session.id = null;
      endListeningTask?.();
      endListeningTask = null;
   }

   function speak() {
      spokenText = ttsText;
      synthesize.run(
         () => {
            return speech.synthesize(ttsText, { voice: voiceID || undefined, rate, pitch, volume });
         },
         {
            summarize: () => {
               return `spoke ${ttsText.length} characters`;
            },
         },
      );
   }

   /** @param {number} value */
   function formatMultiplier(value) {
      return `${value.toFixed(1)}x`;
   }

   onMount(() => {
      if (synthesisUnavailable) {
         return;
      }

      voices.run(
         () => {
            return speech.getVoices();
         },
         {
            summarize: (list) => {
               return `${list.length} voices`;
            },
         },
      );
   });

   onDestroy(() => {
      if (session.id) {
         speech.stopRecognition(session.id).catch(() => {});
      }

      endListeningTask?.();
   });
</script>

<Page
   title='Speech'
   description='Microphone speech-to-text and text-to-speech with system voices.'
   icon={AudioLines}
   featureKeys={listFeatureKeys('speech')}
>
   <Panel
      title='Recognition'
      api={isSessionActive || lastSource === 'session' ? 'speech.startRecognition' : 'speech.recognize'}
      unavailable={recognitionUnavailable}
   >
      <SelectField
         label='Language'
         bind:value={language}
         options={recognitionLanguages}
         disabled={isSessionActive || recognizeOnce.isPending || Boolean(recognitionUnavailable)}
      />

      <div class='speech-actions'>
         <Button
            variant='primary'
            icon={Mic}
            label='Listen once'
            pendingLabel='Listening'
            isPending={recognizeOnce.isPending}
            disabled={isSessionActive || Boolean(recognitionUnavailable)}
            data-action='recognize-once'
            onclick={listenOnce}
         />
         {#if session.phase === 'listening' || session.phase === 'stopping'}
            <Button
               variant='danger'
               icon={Square}
               label='Stop session'
               pendingLabel='Stopping'
               isPending={session.phase === 'stopping'}
               data-action='stop-session'
               onclick={collectSession}
            />
         {:else}
            <Button
               icon={Radio}
               label='Start live session'
               pendingLabel='Starting'
               isPending={session.phase === 'starting'}
               disabled={recognizeOnce.isPending || Boolean(recognitionUnavailable)}
               data-action='start-session'
               onclick={startSession}
            />
         {/if}
      </div>

      {#if session.error}
         <InlineError error={session.error} />
      {:else if session.phase === 'starting' || session.phase === 'listening'}
         <ResultBlock title='Live transcript' meta={[ session.isFinal ? 'final' : 'partial' ]} isBusy>
            <p class='speech-listening'>
               <Signal />
               {session.phase === 'starting' ? 'Opening the microphone' : 'Listening'}
            </p>
            <p class='speech-transcript' class:speech-transcript--partial={!session.isFinal} aria-live='polite'>
               {session.transcript || 'Speak now.'}
            </p>
         </ResultBlock>
      {:else if !recognitionUnavailable}
         <OperationOutput operation={lastResult} emptyMessage='Listen once returns when you stop talking; a live session streams partial text.'>
            {#snippet children(/** @type {RecognitionResult} */ result)}
               <ResultBlock
                  title='Transcript'
                  meta={[
                     typeof result.confidence === 'number' && `${formatPercent(result.confidence)} confidence`,
                     lastResult.durationMs !== null && formatDuration(lastResult.durationMs),
                  ]}
                  copyText={result.text}
                  raw={result}
                  data-testid='speech-result'
               >
                  <p class='speech-transcript'>{result.text || 'No speech recognized.'}</p>
                  {#if result.alternatives.length > 1}
                     <ol class='speech-alternatives' aria-label='Alternatives'>
                        {#each result.alternatives.slice(1) as alternative, index (index)}
                           <li>
                              <span>{alternative.text}</span>
                              {#if typeof alternative.confidence === 'number'}
                                 <span class='speech-alternativeScore'>{formatPercent(alternative.confidence)}</span>
                              {/if}
                           </li>
                        {/each}
                     </ol>
                  {/if}
               </ResultBlock>
            {/snippet}
         </OperationOutput>
      {/if}
   </Panel>

   <Panel title='Synthesis' api='speech.synthesize' unavailable={synthesisUnavailable}>
      <TextField label='Text' bind:value={ttsText} multiline rows={3} disabled={synthesize.isPending || Boolean(synthesisUnavailable)} />

      {#if voices.error}
         <InlineError error={voices.error} />
      {:else if !synthesisUnavailable}
         <SelectField
            label='Voice'
            bind:value={voiceID}
            options={[ { value: '', label: 'System default' } ]}
            groups={voiceGroups}
            hint={voices.result ? `${voices.result.length} voices from speech.getVoices()` : ''}
            disabled={synthesize.isPending}
         />
      {/if}

      <Disclosure summary='Rate, pitch and volume'>
         <RangeField label='Rate' bind:value={rate} min={0.5} max={2} step={0.1} format={formatMultiplier} />
         <RangeField label='Pitch' bind:value={pitch} min={0.5} max={2} step={0.1} format={formatMultiplier} />
         <RangeField label='Volume' bind:value={volume} min={0} max={1} step={0.05} format={formatPercent} />
      </Disclosure>

      <div class='speech-actions'>
         <Button
            variant='primary'
            icon={Play}
            label='Speak'
            pendingLabel='Speaking'
            isPending={synthesize.isPending}
            disabled={!ttsText.trim() || Boolean(synthesisUnavailable)}
            onclick={speak}
         />
         {#if synthesize.durationMs !== null && !synthesize.isPending && !synthesize.error}
            <span class='speech-spoken'>Spoke {spokenText.length} characters in {formatDuration(synthesize.durationMs)}</span>
         {/if}
      </div>

      {#if synthesize.error}
         <InlineError error={synthesize.error} />
      {/if}
   </Panel>
</Page>

<style lang='scss'>
   .speech {
      &-actions {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-2) var(--space-3);
      }

      &-listening {
         display: flex;
         align-items: center;
         gap: var(--space-2);
         color: var(--area-strong);
         font-size: var(--font-size-sm);
         font-weight: var(--font-weight-medium);
      }

      &-transcript {
         font-size: var(--font-size-xl);
         font-weight: var(--font-weight-medium);
         letter-spacing: -0.01em;
         line-height: var(--line-height-prose);

         &--partial {
            color: var(--color-text-muted);
         }
      }

      &-alternatives {
         display: flex;
         flex-direction: column;
         gap: var(--space-1);
         padding-inline-start: var(--space-5);
         margin: 0;
         color: var(--color-text-muted);
      }

      &-alternativeScore {
         margin-inline-start: var(--space-2);
         color: var(--color-text-faint);
         font-size: var(--font-size-sm);
         font-variant-numeric: tabular-nums;
      }

      &-spoken {
         color: var(--color-text-faint);
         font-size: var(--font-size-sm);
      }
   }
</style>
